# File storage

Bugaboo keeps the files people add (attached files, the files of documents and their versions, and the previews it makes of them) in one *File storage*:

- **This computer**: the `files` folder of the data folder. This is where Bugaboo starts.
- **S3-compatible storage**: a storage service that speaks S3, in the cloud or on computers of your own.

Everything that works with files works the same with either. People always get a file through Bugaboo, which checks who may have it every time; the browser never gets an address of the storage. Bugaboo checks every file it reads back from the storage against what it stored, and never gives a file whose bytes changed. The status page says which file storage holds the files, and how many files came back with other bytes.

## The page File storage

*Organization settings › System › File storage* says which file storage holds the files. *Check now* writes a small file there, reads it back and deletes it, and says whether that worked; when it did not, the server log says why. The page changes nothing: the file storage is chosen in `bugaboo.toml`, and the files are moved with the command below. The page also shows that command. You need the permission *Change organization settings*.

## Use S3-compatible storage

You need a bucket and an access key that may write, read and delete in it.

1. Add the settings to `bugaboo.toml` (or set them as environment variables, [Start-up settings](settings.md)):

   ```toml
   files_store = "s3"
   files_s3_address = "https://s3.eu-central-1.example.com"
   files_s3_bucket = "bugaboo-files"
   files_s3_region = "eu-central-1"
   files_s3_prefix = "bugaboo"          # optional: a folder inside the bucket
   files_s3_key_id = "the ID of the access key"
   ```

   The address starts with `https://`. A storage on computers of your own may use `http://`; then the files travel to it unencrypted.

2. Store the secret of the access key. Bugaboo reads it from the standard input, so it never stands on the command line, and keeps it encrypted with the master key. It is never shown again.

   ```sh
   bugaboo files secret
   ```

   Type the secret and press Enter. To change it later, run the command again.

3. Move the files there, with Bugaboo stopped (next section). A new installation without files needs no move: it starts with the storage the settings name.

Bugaboo does not start while the settings name a file storage that does not hold the files yet. It says so, and names the command that moves them.

## Move files

`bugaboo files move --to <storage>` copies every file from the file storage that holds them to the other one, with Bugaboo stopped:

```sh
bugaboo files move --to s3
bugaboo files move --to this-computer
```

Set `files_store` to the storage you move to first. The command reads every file, checks it against what was stored, writes it to the other storage, and reads it back to check the copy. Only when every file is there does Bugaboo use the new storage. If the move stops half way (the storage refused, the connection was lost, a file came back with other bytes), it says how far it came. Run the same command again: it skips what is there and goes on.

The move never deletes anything from the old file storage. Delete the old files by hand when you are sure. To move back from S3-compatible storage, keep its settings in `bugaboo.toml` until the move is done.

## Backups

A backup holds every file, whichever file storage holds them, so a restore needs nothing else: [Backups and restore](backups.md). A backup reads the files from the storage, and checks each on the way, so a backup of a big storage takes as long as reading all of it. A restore writes the files into the storage the settings name.
