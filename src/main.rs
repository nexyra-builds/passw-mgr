use clap::{Parser,Subcommand};
use nexyra_vault::{create_factor_file,default_db,hardware,initialized,isolation,new_factor_destination,Session,VaultError};
use std::{io::{self,Write},path::PathBuf,thread,time::Duration};
use zeroize::Zeroizing;

#[derive(Parser)]
#[command(name="passw",version,about="Nexyra offline KDBX4 password vault (security validation pending)")]
struct Args {
    #[arg(long,global=true)] db:Option<PathBuf>,
    #[arg(long,global=true,help="Path to independent 32-byte factor file (ideally removable)")]
    factor:Option<PathBuf>,
    #[arg(long,global=true,help="Use device TPM/Secure Enclave second factor (still requires master passphrase)")] hardware:bool,
    #[command(subcommand)] cmd:Option<Command>,
}
#[derive(Subcommand)]
enum Command {
    Init {#[arg(long)]create_factor:bool},
    Hardware {#[command(subcommand)] action: HardwareCommand},
    Generate {#[arg(long)]newline:bool},
    List,
    Copy {url:String,#[arg(long)]pending:bool},
    Rotate {url:String,#[arg(long)]newline:bool,#[arg(long)]manual:bool},
    Commit {url:String},
    Cancel {url:String},
    Delete {url:String},
    ChangeMaster,
    ChangeFactor {#[arg(long)]new_factor:PathBuf,#[arg(long)]create_factor:bool},
}
#[derive(Subcommand)]
enum HardwareCommand {
    Status,
    Enroll,
    Revoke,
}
fn ask(message:&str)->io::Result<String>{
    print!("{message}");io::stdout().flush()?;
    let mut s=String::new();io::stdin().read_line(&mut s)?;
    Ok(s.trim().to_owned())
}
fn secret(message:&str)->io::Result<Zeroizing<String>>{Ok(Zeroizing::new(rpassword::prompt_password(message)?))}
fn confirm(message:&str)->io::Result<bool>{Ok(ask(message)?.eq_ignore_ascii_case("yes"))}
fn copy(secret:&str)->Result<(),Box<dyn std::error::Error>>{
    // Terminal history never contains the secret. Best-effort clipboard expiry.
    let mut clipboard=arboard::Clipboard::new()?;
    clipboard.set_text(secret.to_string())?;
    println!("Secret copied to clipboard; Nexyra will clear it after 15 seconds if unchanged.");
    thread::sleep(Duration::from_secs(15));
    if clipboard.get_text().ok().as_deref()==Some(secret){let _=clipboard.set_text(String::new());}
    Ok(())
}
fn main()->Result<(),Box<dyn std::error::Error>>{
    #[cfg(unix)] if unsafe {libc::geteuid()}==0 {return Err("Do not run passw using sudo/root".into());}
    let args=Args::parse();let db=args.db.unwrap_or_else(default_db);
    // Neither command-line overrides nor GUI settings can target Authenticator.
    isolation::validate_vault_path(&db)?;
    if db.exists() && !db.is_file(){return Err("vault path must be a regular file".into());}
    if let Some(Command::Hardware{action:HardwareCommand::Status})=&args.cmd {
        let state=hardware::status(&db);
        println!("Hardware: {} | Available: {} | Enrolled: {}",
            state.provider,state.provider_reachable,state.enrolled);
        println!("Hardware unlock always requires the MASTER PASSPHRASE; keep the 32-byte recovery factor file offline.");
        return Ok(());
    }
    let portable=|p:Option<PathBuf>|->Result<PathBuf,Box<dyn std::error::Error>>{
        Ok(match p{Some(v)=>v,None=>PathBuf::from(ask("Recovery factor-file path: ")?)})
    };
    if matches!(&args.cmd,Some(Command::Init{..})){
        if args.hardware{return Err("create using the recovery key file first, then run `passw hardware enroll`".into());}
        if initialized(&db){return Err(Box::new(VaultError::Exists));}
        let requested_factor=portable(args.factor)?;
        let factor=if let Some(Command::Init{create_factor:true})=&args.cmd {
            let destination=new_factor_destination(&requested_factor)?;
            create_factor_file(&destination)?;
            println!("Recovery key generated at {}. Keep a separate OFFLINE backup; never overwrite the file.",destination.display());
            destination
        } else {requested_factor};
        let master=secret("New master passphrase: ")?;
        let repeat=secret("Confirm master passphrase: ")?;
        if master!=repeat{return Err("master passphrases did not match".into());}
        let _session=Session::create(db,master.to_string(),&factor)?;
        println!("Created portable KDBX4 vault. Your master AND external factor are required for recovery.");
        return Ok(());
    }
    if !initialized(&db){return Err("Vault not initialized; use: passw init --create-factor --factor /media/usb/recovery.key".into());}
    if let Some(Command::Hardware{action:HardwareCommand::Enroll})=&args.cmd {
        if args.hardware{return Err("enroll from a portable file factor (omit --hardware)".into());}
        let factor=portable(args.factor)?;
        if !confirm("Have you made and tested a separate OFFLINE backup of the factor file? Type yes: ")? {
            return Err("hardware enrollment cancelled; recovery factor backup required".into());
        }
        let master=secret("Master passphrase: ")?;
        let vault=Session::unlock(db,master.to_string(),&factor)?;
        vault.enroll_hardware(master.to_string(),&factor)?;
        println!("Device-backed factor enrolled. TEST `passw --hardware list` now; retain the recovery key file OFF DEVICE.");
        return Ok(());
    }
    if args.hardware && args.factor.is_some(){return Err("choose --hardware OR --factor, not both".into());}
    let factor=if args.hardware{None}else{Some(portable(args.factor)?)};
    let master=secret("Master passphrase: ")?;
    let mut vault=if args.hardware{
        Session::unlock_hardware(db,master.to_string())?
    }else{
        Session::unlock(db,master.to_string(),factor.as_deref().unwrap())?
    };
    if let Some(Command::Hardware{action:HardwareCommand::Revoke})=&args.cmd {
        if !confirm("Revoke this device's hardware enrollment? Confirm your OFFLINE key-file recovery works first. Type yes: ")? {return Ok(());}
        vault.revoke_hardware()?;
        println!("Device hardware enrollment revoked; use master + portable recovery file to unlock.");
        return Ok(());
    }
    match args.cmd {
        Some(Command::List)=>{
            for e in vault.list(){println!("{}   •••••••••••• {}",e.url,if e.pending{"[ROTATION PENDING]"}else{""});}
        }
        Some(Command::Generate{newline})=>{
            let url=ask("Enter URL: ")?;
            vault.generate(&url,newline)?;
            println!("Generated 39-character password for {url}; encrypted and saved.");
            if let Some(value)=vault.get(&url){copy(value.as_str())?;}
        }
        Some(Command::Copy{url,pending})=>{
            let value=if pending{vault.pending(&url)}else{vault.get(&url)}.ok_or(VaultError::NotFound)?;
            copy(value.as_str())?;
        }
        Some(Command::Rotate{url,newline,manual})=>{
            let manual_secret=if manual{Some(secret("Enter proposed replacement password: ")?)}else{None};
            vault.begin_rotation(&url,newline,manual_secret.as_deref().map(|s|s.as_str()))?;
            println!("New candidate saved ENCRYPTED as pending. Existing site password is untouched.");
            if let Some(value)=vault.pending(&url){copy(value.as_str())?;}
            println!("Update the password on the WEBSITE and verify login. Run `passw commit <url>` to activate it, or `passw cancel <url>` to discard it.");
        }
        Some(Command::Commit{url})=>{
            if confirm("Have you changed the website password and VERIFIED login? Type yes: ")?{
                vault.finish_rotation(&url,true)?;
                println!("Committed rotation. Previous value is no longer active in the vault; encrypted backups may retain it.");
            }else{println!("Pending rotation preserved. No changes to active password.");}
        }
        Some(Command::Cancel{url})=>{
            if confirm("Discard candidate and keep the OLD stored password? Type yes: ")?{
                vault.finish_rotation(&url,false)?;println!("Pending candidate removed from live vault.");
            }
        }
        Some(Command::Delete{url})=>{
            if ask(&format!("Type DELETE to remove {url} from the live vault: "))?=="DELETE"{
                vault.delete(&url)?;
                println!("Deleted from live vault. Old encrypted backups/snapshots may retain the password.");
            }else{println!("Cancelled.");}
        }
        Some(Command::ChangeMaster)=>{
            let current=secret("Current master passphrase: ")?;
            let replacement=secret("New master passphrase: ")?;
            let repeated=secret("Confirm new master passphrase: ")?;
            if replacement!=repeated{return Err("new passphrases did not match".into());}
            if args.hardware {vault.change_master_hardware(current.to_string(),replacement.to_string())?;}
            else {vault.change_master(current.to_string(),replacement.to_string(),factor.as_deref().unwrap())?;}
            println!("Master passphrase changed; existing encrypted backups may require the previous passphrase.");
        }
        Some(Command::ChangeFactor{new_factor,create_factor})=>{
            if args.hardware{return Err("first use `passw hardware revoke` and recover via your independent factor file".into());}
            let new_factor=if create_factor {
                let destination=new_factor_destination(&new_factor)?;
                create_factor_file(&destination)?;
                println!("New recovery key generated at {}. Back it up separately.",destination.display());
                destination
            } else {new_factor};
            let current=secret("Confirm master passphrase: ")?;
            vault.change_factor(current.to_string(),factor.as_deref().unwrap(),&new_factor)?;
            println!("Factor changed. Preserve prior factor while backups encrypted under it are needed.");
        }
        Some(Command::Init{..})|Some(Command::Hardware{..})=>unreachable!(),
        None=>loop {
            let line=ask("passw [passw/list/copy/rotate/commit/cancel/delete/exit]> ")?;
            if line.eq_ignore_ascii_case("exit"){break;}
            if line=="passw"{
                let url=ask("Enter URL: ")?;
                let nl=confirm("Include random newline (many websites reject it)? Type yes: ")?;
                vault.generate(&url,nl)?;
                println!("Password generated and stored. It will be copied for 15 seconds.");
                if let Some(value)=vault.get(&url){copy(value.as_str())?;}
            }else if line=="list"{
                for e in vault.list(){println!("{}  •••••••••••• {}",e.url,if e.pending{"[PENDING]"}else{""});}
            }else if let Some(url)=line.strip_prefix("copy "){
                if let Some(value)=vault.get(url){copy(value.as_str())?;}else{println!("No matching URL");}
            }else if let Some(url)=line.strip_prefix("rotate "){
                vault.begin_rotation(url,false,None)?;
                if let Some(value)=vault.pending(url){copy(value.as_str())?;}
                println!("Candidate is pending. Verify at the site, then `commit {url}`.");
            }else if let Some(url)=line.strip_prefix("commit "){
                if confirm("Verified login at the website? Type yes: ")?{vault.finish_rotation(url,true)?;println!("Committed.");}
            }else if let Some(url)=line.strip_prefix("cancel "){
                if confirm("Discard candidate? Type yes: ")?{vault.finish_rotation(url,false)?;println!("Cancelled.");}
            }else if let Some(url)=line.strip_prefix("delete "){
                if ask("Type DELETE to confirm: ")?=="DELETE"{vault.delete(url)?;println!("Deleted from active vault.");}
            }else{println!("Available: passw, list, copy <url>, rotate <url>, commit <url>, cancel <url>, delete <url>, exit");}
        },
    }
    Ok(())
}
