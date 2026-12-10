# AI apps: connecting Claude Code

An **AI app** is a tool outside Bugaboo, such as Claude Code or Claude Desktop, that works with your account through **MCP**, the open way in which AI tools talk to a program such as Bugaboo. It always works as you and never does more than you can. [The AI guide](literacy.md) says what that means; [Connected apps](../access-keys/connected-apps.md) says how you allow an app and how you take it back.

AI apps are off at the start (an upgrade from an older version keeps them as they were). An administrator switches them on or off for the whole organization (*Organization settings › Connections › AI apps*, which also holds the web addresses apps may come back to; *Connect an AI app* leads there, and switching AI apps on offers *Connect an app now*) or for one project (the switch *AI apps in this project* in its settings). The assistant and agents have switches of their own: switching the assistant off does not switch AI apps off.

## Where to start: Connect an AI app

*My settings › Connect an AI app* shows the address of your Bugaboo for AI apps, with a button that copies it, and what to type in Claude Code, Claude Desktop and other apps. Quick search finds it by "MCP", "Claude" or "AI app". If AI apps are switched off, the page says so, and an administrator finds the way to the switch there.

Give an app exactly the address the page shows. It is the public address of Bugaboo followed by `/mcp`. An address that names the server another way, by its IP address for example, is refused when the app signs in.

## Connecting Claude Code

1. In a terminal, add Bugaboo as an MCP server of Claude Code, with the address from the page:

   ```text
   claude mcp add --transport http bugaboo https://your-bugaboo.example/mcp
   ```

2. Start Claude Code and type `/mcp`. Bugaboo asks you to sign in: your browser opens the page "Claude Code wants to work with your account". Sign in if you are not, look at what it asks, type your password, and press **Allow**. Press **Cancel** and nothing is allowed.
3. Back in Claude Code, ask something about your issues, for example "What is on my list in the project WEB?".

Claude Code runs on your own computer, so nobody has to set it up for it: it tells Bugaboo who it is and the page sends the answer back to your computer. An app that runs on the web signs in only from a web address an administrator allowed.

## Connecting Claude Desktop

Claude Desktop can reach Bugaboo in two ways:

- **As a custom connector**, under *Settings › Connectors › Add custom connector*, with the address from the page. Claude then reaches Bugaboo from Anthropic's servers, not from your computer, so this works only if Bugaboo can be reached from the internet over HTTPS on the usual port 443.
- **Through the bridge `mcp-remote`**, for a Bugaboo inside your organization. It needs Node.js on your computer. Add Bugaboo to the file `claude_desktop_config.json` (on Windows in the folder `%APPDATA%\Claude`, on a Mac in `~/Library/Application Support/Claude`) and start Claude Desktop again. Your browser then opens Bugaboo, where you press **Allow**.

The page *Connect an AI app* shows these settings with your address, ready to copy:

```json
{
  "mcpServers": {
    "bugaboo": {
      "command": "npx",
      "args": [
        "-y",
        "mcp-remote",
        "https://your-bugaboo.example/mcp"
      ]
    }
  }
}
```

## Other apps

Add the address to the app as an MCP server over HTTP (streamable HTTP). An app that signs in the way MCP describes opens Bugaboo in your browser, where you press **Allow**. An app that cannot sign in that way can use an [access key](../access-keys/README.md) instead: it sends the header `Authorization: Bearer <your access key>`. The key works only while AI apps are switched on and until it runs out; a key that ran out is answered 401, like a key that never existed.

## A certificate Bugaboo created itself

If your browser warned about the certificate of Bugaboo, Bugaboo uses a certificate it created itself. Apps built on Node.js, such as Claude Code and `mcp-remote`, refuse such a certificate until you tell them about it. An administrator finds where the file is, and the button **Download the certificate**, on the page *Connect an AI app*; everybody else asks an administrator for the file. Only the public certificate is shared, never its key. Save it on your computer. Then, on Windows, run this once in a terminal and open a new terminal:

```text
setx NODE_EXTRA_CA_CERTS "<the place of the certificate file>"
```

On a Mac or Linux, put `export NODE_EXTRA_CA_CERTS=<the place of the certificate file>` in the settings of your shell.

## What happens next

- Each session of the app is one **run**. You can see its changes and undo them in one step with **Undo the run**.
- What the app writes is marked **Written by an AI app**, with its name.
- It can look at what you may look at. If you allowed *See and change*, it can also change what you may change, with the limits in [the AI guide](literacy.md).
- It can search and read the documents you may read (`search_documents`, `get_document`), never those of a project marked *Never sent to AI* or of a restricted folder kept from AI. With *See and change* it can write a new page where you may change documents (`create_page`), marked *Written by an AI app*; it never changes, moves, locks or deletes a page or a file that exists. A page that starts from a ready-made page needs a session in the app, so an app writes its own text.
- Every tool that changes something takes an extra argument `preview`. With `preview` set to true the app only asks what the call would change: Bugaboo answers with what the issue is now and what it would be, saves nothing and writes no entry in the history or in the run. The same call without `preview` changes. A preview is checked against your rights like the change itself, so a *See only* app is refused, and it counts toward the same limit of calls and is not counted as a change.
- You see the apps you allowed in *My settings*, under *Connected apps*, and press **Take back** to end one at once.
- Your data goes where the app sends it. Bugaboo's agreement with the provider of the assistant does not cover it: an app such as Claude Code sends to its own vendor, under your organization's own agreement with that vendor.

## Limits for programs that call `/mcp` themselves

Claude Code and the other MCP apps wait by themselves. A program that sends its own HTTP requests to `/mcp` needs to know how Bugaboo says "wait":

- One app or one key may call only so many times a minute, and one person only so many times over all their apps and keys. Every message to `/mcp` counts.
- A **tool call** over the limit is answered with HTTP `200` and a result with `isError: true`, whose text says how many seconds to wait, and with the header `Retry-After`. Nothing of the call is done. The answer is a result so that the AI reads it and waits; a program reads `Retry-After` or `isError`, not only the status.
- **Every other message** over the limit (`initialize`, `tools/list`, a read of a resource) is answered with HTTP `429` and `Retry-After`.
- An **agent** is also held to a number of changes a minute, which its person may set. An agent that goes over it is **paused**, not told to wait: its person sees which limit it reached and presses *Resume*.
- A message has a largest size; a bigger one is answered `413` before it is read. A message is sent as `application/json`; another type is answered `415`.

How many calls and changes a minute, and how big a message may be, is on [the page of numbers](numbers.md).

## Agents are different

An agent is not an app you sign in with. It has its own key and works on issues you hand over to it. See [Agents](../agents/README.md).
