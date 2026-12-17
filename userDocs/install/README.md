# Install Bugaboo

Bugaboo is one program. You put it on a computer, answer a few questions, and start it. After that you do everything else in your browser.

Choose the page that fits your computer:

- [Install on Windows](windows.md)
- [Install on Linux](linux.md)
- [Install on Windows with WSL](wsl.md)

When Bugaboo runs, create your own account: [Your first sign-in](../sign-in/first-sign-in.md).

Bugaboo backs itself up every night. How backups work and how to restore one: [Backups and restore](backups.md). How to upgrade to a new version, and how Bugaboo finds its way back when an upgrade fails: [Upgrade Bugaboo](upgrade.md). Where Bugaboo keeps the files people add, and how to keep them in S3-compatible storage: [File storage](file-storage.md).

Check every download before you install it: [Check a download](verify-a-download.md). A new release replaces the old program: [Upgrade Bugaboo](upgrade.md).

## What the questions are about

The command `bugaboo setup` asks these questions. Press Enter to accept the answer in brackets.

| Question | What to answer |
| --- | --- |
| Where should Bugaboo keep its data? | The path of a folder. Everything Bugaboo stores goes there. Back this folder up. |
| Who should be able to open Bugaboo? | `127.0.0.1` for this computer only, or `0.0.0.0` for everyone who can reach this computer. |
| Which port should Bugaboo listen on? | The suggestion is fine unless another program uses it. Bugaboo tells you when the port is busy. |
| How should the connection be secured? | `self-signed` lets Bugaboo create its own certificate. Browsers warn about it until you trust it. Choose `files` if you already have a certificate, or `off` only on this computer or behind a proxy that does HTTPS. |
| Which web address will people type? | The address people use in their browser, for example `https://bugaboo.example.com`. Passkeys belong to the host name of this address. |
| Which database? | `built-in` is right for a start. |

Your answers are saved in the settings file `bugaboo.toml`. You can run `bugaboo setup` again later. It asks before it replaces the file, or you add `--overwrite`.

To skip the questions, for example in a script, run `bugaboo setup --non-interactive` with the options you want. Run `bugaboo setup --help` to see them.

Every setting of `bugaboo.toml` can also come from an environment variable, `BUGABOO_` followed by its name in capitals, such as `BUGABOO_PORT`. A variable is stronger than the file, and an option on the command line is stronger than both. [Start-up settings](settings.md) lists every setting with its variable.

## The web address people type (`public_url`)

When Bugaboo listens on every address (`0.0.0.0`), or sits behind a proxy, it cannot know which address people type in the browser, and it says so when it starts. Set the address in one of three ways:

- Run `bugaboo setup` again and answer the question *Which web address will people type?*.
- Write it into `bugaboo.toml`: `public_url = "https://bugaboo.example.com"`.
- Set the environment variable `BUGABOO_PUBLIC_URL` to it, for example for a service or a container.

Use the address exactly as people type it, with `https://` and, if it is not 443, the port. Passkeys and the sign-in of AI apps belong to this address.

## When other accounts can open the data folder

When Bugaboo starts, it checks whether other accounts on the computer can open the data folder, the database, the attachments, the backups or the setup code file. It does not change rights you set yourself, in case you set them on purpose; it warns, and the warning gives the command that takes the rights of the other accounts away.

- On Linux, as the account that runs Bugaboo: `chmod go-rwx '<path>'`. A folder needs no `-R`: once other accounts cannot enter it, they cannot reach anything inside, and what Bugaboo makes inside is private already.
- On Windows, in a command window, for a folder:

  ```text
  icacls "<path>" /reset && icacls "<path>" /inheritance:r /grant:r "*<account>:(OI)(CI)F"
  ```

  and for a file, such as the database, which the administrators of the computer may still read:

  ```text
  icacls "<path>" /reset && icacls "<path>" /inheritance:r /grant:r "*<account>:F" /grant:r "*S-1-5-32-544:R"
  ```

  The first command removes every entry that was added by hand, such as a right for everyone to read; the second keeps only the account that runs Bugaboo. `<account>` is the security identifier of that account, which the warning fills in, so copy the line from the warning. If Bugaboo cannot find out the account, the warning sends you to the *Security* tab of the properties instead.

## Rights of the program and its settings

Whoever can change the program, a file beside it, a folder above it or the settings file can get Bugaboo to run their own code, with the rights of Bugaboo and with its data. And the settings file can hold the password of the database. So only the account that runs Bugaboo and the administrators of the computer (root on Linux) may change them, and only they may read the settings file and the private key of your own certificate.

- `bugaboo setup` writes the settings file so that only your account (and, on Windows, the administrators) can read it.
- `bugaboo service install` refuses a program, a folder above it or a folder of the settings file that other accounts can change, and a program inside the data folder, and says which path it is. On Windows, put the program and its settings file in a folder of their own in Program Files: other accounts cannot change it. A folder created directly on drive `C:` lets every signed-in account change what is in it. On Linux, the program, its folder and every folder above it must belong to root and nobody else may write to them, as in `/opt/bugaboo`. On Windows the install then lets the account of the service read the settings file and the administrators change it, and nobody else.
- At every start, and on the status page under *Program and settings rights*, Bugaboo says when other accounts can change the program or its settings, or read the settings file or the private key of your certificate. It changes nothing: take the rights of the other accounts away (on Linux `chown root:` and `chmod go-w`, for the key `chmod go-rwx`; on Windows on the *Security* tab of the properties) or move Bugaboo to a folder like the ones above.

## Your own certificate before the first start

If you already have a certificate, put the files into a folder named `tls` inside the data folder before Bugaboo has ever started, and choose `files` in the questions above. When you then run `bugaboo service install`, Bugaboo refuses the folder, because it holds files that Bugaboo did not create, and the message names the flag `--take-over-data-folder`. Run the command again with that flag to let the service take the folder over. The flag takes over nothing else: a folder with any other files in it is still refused.

## The setup code

The first time Bugaboo starts, nobody has an account. So that only you can create the first one, Bugaboo creates a setup code. It works once and changes every time Bugaboo starts.

- When you start Bugaboo yourself with `bugaboo serve`, the code is shown in that window, on the line that starts with "Setup is open". Look there first.
- Only when Bugaboo runs as a service is the code saved in a file instead, `setup-code.txt` inside the data folder. A Bugaboo that you started in a window has no such file.

## Keep the key files safe

Bugaboo keeps secrets in its database, such as the keys of code apps. The key files that open them are in the folder `keys` inside the data folder. Backups are encrypted with them too: whoever loses the key files loses every encrypted backup, and key files that lie around are a risk. Copy them to a safe place, away from the server and the backups, once Bugaboo has started for the first time, and again after every `bugaboo rotate-key`:

```text
bugaboo keys export <folder>
```

The folder can be on a USB stick. A stick with the file system FAT32 or exFAT cannot keep the copies private to you: anybody who gets the stick can read them. Keep it somewhere safe.

### When Bugaboo runs as a service

The key files, the database and the security log belong to the account of the service. The commands `bugaboo keys export`, `bugaboo keys drop`, `bugaboo rotate-key` and `bugaboo security-log verify` therefore check which account runs them. On Linux they refuse to run from another account (root included), and say so: a command from another account could leave files that the service can no longer read. Run them as the account of the service, and name the settings file of the service with `--config`:

- On Linux: `sudo -u bugaboo bugaboo keys export <folder> --config <settings file>`

  The folder for `keys export` must be one that the user `bugaboo` can write to, for example a new folder that you created for it with `sudo install -d -o bugaboo -g bugaboo -m 700 <folder>`. The copies belong to `bugaboo` and only `bugaboo` can read them. Move them to your safe place as an administrator.
- On Windows the commands run when the account you use can open the key files, and refuse when it cannot. Which accounts can depends on how Bugaboo was installed, and has not been tried with a service yet. If a command refuses, it says so. The account of the service is `NT SERVICE\Bugaboo`. It has no password, so you cannot sign in as it.
