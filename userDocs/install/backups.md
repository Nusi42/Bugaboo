# Backups and restore

**Export the keys first, and keep them somewhere else than on the server.** Backups are encrypted, and only the key files of your installation open them. Whoever loses the key files loses every encrypted backup: nobody can open them again, not even the makers of Bugaboo. Run `bugaboo keys export <folder>` once now, and again after every `bugaboo rotate-key`.

A backup is one file that holds the organization's data and its attached files at one moment. It holds no keys. Bugaboo creates backups while people go on working, so you never have to stop it for one.

## What a backup holds

- The database: every issue, comment, setting and person, as they were at the moment of the backup.
- The files that the database points to, whichever [file storage](file-storage.md) holds them. A file that somebody adds after that moment is not in the backup. A restore writes them into the file storage the settings name.
- A copy of the replay list: the people who were removed or switched off, and the keys, accesses of AI apps and passkeys that were taken back. A restore does these again, so an old backup cannot bring them back.

A backup holds no keys. Keep the exported keys apart from the backups, in another safe place. Whoever has a backup and the keys can read everything Bugaboo stores.

## Encrypted backups

A new installation encrypts every backup. Only a short start of the file can be read without the keys: the version of Bugaboo, the moment, and the name of the master key that opens it, like `k1`.

**An installation from before encrypted backups** (0.7 or older) goes on as before: its backups are not encrypted until an administrator switches it on. Before that, two things are needed, and Bugaboo checks both:

1. Run `bugaboo keys export <folder>` on the server, and move the folder to a safe place that is not on the server.
2. Confirm, when you switch it on, that the exported keys are kept somewhere else.

Backups from before stay as they are. A restore takes both kinds.

**A new master key.** `bugaboo rotate-key` makes a new master key for the backups from now on, so export the keys again afterwards. The old keys stay in the key file as long as a backup may need them. A backup that is not encrypted needs the old keys too, for the passwords and keys stored in it. Every backup notes which keys it needs: the key it is encrypted with, and the keys of the passwords and keys stored in it. A backup encrypted with a key that the key file does not have any more cannot be read, so `bugaboo keys drop` names it for every key. While a backup is being created, `bugaboo rotate-key` keeps every old key; the next `bugaboo rotate-key` gives up those that no backup needs. To give one up yourself, run `bugaboo keys drop <key>`: it names the backups it finds that need the key, encrypted or not, and changes nothing yet. With `--confirm` it gives the key up, and nobody can open those backups any more, nor copies of them that lie somewhere else. While a backup is being created, it lists nothing and gives up no key: try again when the backup is done. A backup that starts while `bugaboo keys drop` runs waits until it is done, also when it only lists.

**Before an upgrade**, Bugaboo creates a backup in the same way as the others. When backups are encrypted and the key files are missing, the upgrade stops before it changes anything. Put the key files back with `bugaboo keys import <folder>`, then start Bugaboo again.

The file is called `bugaboo-<moment>-<version>.backup`, for example `bugaboo-20261118T031500Z-0.6.0.backup`. The moment is in UTC. A backup that you create by hand, on the page or on the command line, is called `bugaboo-by-hand-<moment>-<version>.backup`, so its name still says so after a restore. A backup that a new version created before it changed the database is called `bugaboo-before-upgrade-<moment>-<version>.backup`: [Upgrade Bugaboo](upgrade.md).

## Where backups go

Backups go into the `backups` folder of the data folder. An administrator can name another folder in *Organization settings › System › Backups* (*Folder of the backups*), and `bugaboo backup --to <folder>` puts one backup somewhere else. The folder must be one that only the account that runs Bugaboo can open: Bugaboo refuses a folder that other accounts can open. The folder of the settings must also be on a disk of the server itself: Bugaboo refuses a shared folder of another computer (`\\server\share`, `//server/share`, or a drive letter or a mount that leads to one, where the system tells), when it is saved and when a backup runs, because the server would sign in to the other computer with its own account and copy the whole database there. To keep backups on another computer, copy them there, or run `bugaboo backup --to <folder>` on the server, which is your choice as the person who runs the server. A change of the folder, like every setting of backups, is in the security log.

Backups are as private as the data folder. Copy them to another disk or computer as well, so a broken disk does not take the data and the backups together.

**While a backup is created**, Bugaboo copies the database, the attached files and the replay list into a work folder in the `backups` folder of the data folder, unencrypted, and deletes it when the backup is done. Only there, beside the data itself, is data unencrypted on the disk while a backup or a restore runs. The folder of the backups only gets the finished file, which is written as `<name>.partial` until it is whole: encrypted, when backups are encrypted. If the server stops in the middle, at most that file is left there; it is not listed, and the next backup into that folder deletes it once nothing has written to it for a minute. Bugaboo tells such a file from one that a backup still writes by a lock that the backup holds on it. On a folder shared by several computers, they may not see each other's locks: let only one computer create backups into one shared folder.

## Backups every day

Bugaboo creates a backup every night at the quiet hour of the organization (*Create a backup every day*, on at the start). It keeps the newest backup of each of the last 7 days and of each of the last 4 weeks (*Daily backups to keep*, *Weekly backups to keep*) and deletes the others; the days and weeks are those of the time zone of the organization (*Region › Time zone*), or UTC when none is set. A backup that you create by hand counts among them too, and it is also kept for at least 7 days from its moment (as many days as *Daily backups to keep* says), even when a newer backup of the same day exists. So a backup you create before a risky change is still there after the next daily backup. To keep one longer, copy its file to another folder. A backup created by hand with Bugaboo 0.6 or older does not have the name that says so, so only the newest of its day is kept. A backup that a restore created of what was there before is kept for the keep period of the security log (*Organization settings › Security*), whatever these settings say. Of the backups created before an upgrade, the newest 3 are kept (*Backups before an upgrade to keep*). When *Folder of the backups* names another folder, the backups still in the `backups` folder of the data folder are listed with the others and follow the same rules. A file whose name Bugaboo did not create is never deleted. A stored file that is missing from the disk while a backup runs is left out of it, and the server log says which.

## Create a backup now

On the command line of the server:

```text
bugaboo backup
```

It goes into the folder of the settings (see "Where backups go"), or into the one you name with `--to`. The command says the name, the size and the folder of the new backup. `bugaboo backup list` lists the backups in the folder of the settings and those in the `backups` folder of the data folder, each with its path.

People with *Change organization settings* can create one from the page *Organization settings › System › Backups* too (see "The Backups page" below). Every backup is written to the security log with its name, who created it and its checksum.

## The Backups page

Open *Organization settings*, then "Backups". It needs *Change organization settings*.

- At the top it says where backups are and that each one holds all the data of the organization and its attached files, but no keys.
- "Daily backups" has the same settings as above: whether Bugaboo creates a backup every day, and how many daily and weekly backups it keeps. A change is saved at once.
- **Create a backup now** creates a backup while people go on working. The server creates it in the background, so it may take minutes on a large organization, and you may leave the page meanwhile. Beside the button it says "Creating the backup…" until the backup is there, also when you open the page again; the new backup then comes in at the top of the list, and nothing else on the page moves. If the backup could not be created, it says "Backup not created" and that you can try again; the log of the server says why. If another backup is being created, the page says so: wait until it is done and try again.
- "All backups" lists the backups newest first: the name, the moment, the size and who or what created it (the daily backup, a person, the command line, an upgrade, or a restore). Click a backup to choose it.
- "Restore a backup" shows the command that restores the chosen backup, with its name filled in. Copy it into the command line of the server. The page has no button that restores, because a restore needs the server to be stopped.

## Restore a backup

A restore puts the data of a backup back in place of what is there now. It runs on the command line of the server, with the server stopped, as the account that runs Bugaboo (the same as `bugaboo rotate-key`).

1. Stop Bugaboo (the service, or the window where `bugaboo serve` runs).
2. Run:

   ```text
   bugaboo restore <the backup file>
   ```

3. Start Bugaboo again.

The restore:

- checks the whole backup first: a damaged backup, one from a newer Bugaboo, or one of another kind of database is refused, and nothing changes;
- opens an encrypted backup with its master key; when the key files here do not have that key, it says which one is missing, and nothing changes;
- checks that this installation's keys sealed the backup, so a file that another installation or somebody else wrote, or changed, is refused, and nothing changes;
- checks that the keys of this installation are the keys of the backup and open its stored secrets; when they are not, it stops before anything changes and says which command to run;
- creates a backup of what is there now, so you can go back to it the same way;
- puts the data and the files back, and brings an older backup up to this version of Bugaboo;
- signs everybody out;
- takes the settings of the backup, but never makes backups less protected: when backups were encrypted before and the backup says they are not (an older backup, or one of Bugaboo 0.7 or older), they stay encrypted, the restore says so, and the security log names the change. Only an administrator can switch the encryption off, on the *Backups* page;
- does again what the replay list says (see below);
- checks the security log, writes into it what was restored and which entries are gone, and starts its anchor again from the restored log, so the status page stays green.

A backup created by this version of Bugaboo cannot be restored by an older one, which refuses it and changes nothing; backups of older versions restore here.

Every other change after the moment of the backup is gone, password and role changes included. The restore says so at the end: tell the people concerned.

If the restore stops half way, it says so, and names the backup of what was there before with the command that puts it back.

### On another computer

1. Install Bugaboo on the new computer, but do not start it.
2. Copy the key files you exported: `bugaboo keys import <folder>`. It never replaces a key that the data of an installation needs.
3. Restore the backup: `bugaboo restore <the backup file> --replay-list <folder>/replay.list`. The replay list beside the exported keys is read together with the one in the backup, so nothing that was taken back after the backup comes back.
4. Start Bugaboo.

## The replay list

Some things must stay done even after a restore of an older backup: a person who was removed or switched off, and a key, the access of an AI app or a passkey that was taken back. Bugaboo writes each of them to the replay list in the data folder, and keeps a copy in every backup and beside the exported keys. A restore reads all the copies it can find and does again every line that is newer than the backup.

## How much room a backup takes

A backup is about as big as the database, the attached files and their previews together, encrypted or not. While it is created, the work folder in the data folder holds a copy of the database, and copies of the attached files and their previews when they are kept in [S3-compatible storage](file-storage.md); files kept on the server are read where they lie. Before it copies anything, Bugaboo checks that the disk of the data folder has room for the work folder, and the disk of the folder of the backups room for the backup, each with 1 GB left free besides. When both folders seem to be on one disk, the folder with less free room needs room for both. Otherwise Bugaboo refuses the backup and says which folder lacks room and how much it needs, on the command line and in the log of the server. The *Backups* page tells the person who pressed *Create a backup now* that there was not enough room. While the built-in database is copied, the file it writes its newest changes into grows by the changes saved during the copy, and shrinks again after it.
