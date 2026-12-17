# Build an app for Plutos

A Plutos app is a normal Linux app. Write it in GTK, Qt, Electron or whatever you like; there is nothing of ours to install first. What makes it good on Plutos is that **two kinds of users can work it: a person, and the assistant they chose.**

The assistant doesn't need a special version of your app. It reads the names of your buttons and fields, the same names a screen reader says out loud. Give everything a clear name and you have helped both.

## What works today

| What you want to do | Today |
|---|---|
| Run any Linux app on Plutos | Yes |
| Have it show in the Plutos App store | Yes, through Flathub, the Snap Store or Ubuntu's archive |
| Let the assistant read and use your app by name | Yes, through accessibility names (this guide) |
| See your app the way the assistant sees it | Yes, with `pikko pap dump` |
| Teach the assistant commands of your own, such as "export as PDF" | Not yet. That is the [Plutos Agent Protocol](#later-speak-the-protocol-yourself), an open draft |

You need a computer running the Plutos desktop. Plutos was called Pikko before, so its command is still `pikko`.

## Your first app in ten minutes

The example is a shopping list in one Python file: [`examples/shopping-list`](../../examples/shopping-list/shopping_list.py). It is tested on every change to Plutos.

**1. Get it and run it.**

```sh
sudo apt install git python3-gi gir1.2-gtk-4.0
git clone --depth 1 https://github.com/plutos-operating-system/plutos-os.git
cd plutos-os/examples/shopping-list
python3 shopping_list.py
```

**2. Look at it as the assistant does.** Leave the app open. In a second terminal:

```sh
pikko screen-access on
pikko pap dump --window "Shopping list"
```

You get the window as a list of named parts, in JSON. You should find your field, "Item", and your buttons, "Add" and "Delete ticked items". Nothing leaves your computer, and passwords are left out.

If a part is missing or has no name, the assistant has to guess from a picture, and so does a blind person's screen reader.

**3. Break it, to see why it matters.** Delete the line that begins `add.update_property`, start the app again and repeat step 2. The button with the plus sign no longer says "Add". Put the line back.

**4. Ask for something.** This step needs an assistant connected in Settings that can use the screen. Open it and type:

> Add milk and bread to my shopping list

Then try "Delete the ticked items". Plutos should ask you before it presses that button, because of the word "Delete".

## Five rules for an app that works for everyone

### 1. Every field has a name

Tie the label to the field. A grey hint inside the field is not a name: it goes away when someone types.

```python
label = Gtk.Label(label="_Item", use_underline=True)
label.set_mnemonic_widget(entry)
```

| Toolkit | How |
|---|---|
| GTK 4 | `label.set_mnemonic_widget(field)` |
| Qt | `label->setBuddy(field)`, or `field->setAccessibleName("Item")` |
| Web and Electron | `<label for="item">Item</label>` |

### 2. A button with only a picture needs a name too

| Toolkit | How |
|---|---|
| GTK 4 | `button.update_property([Gtk.AccessibleProperty.LABEL], ["Add"])` |
| Qt | `button->setAccessibleName("Add")` |
| Web and Electron | `<button aria-label="Add">` |

### 3. Use real controls

A real check box tells the assistant that it can be ticked and whether it is. A drawing of one tells it nothing. If you must draw your own, give it a role, a name and a state.

### 4. Say what a button really does

Plutos decides when to ask the person, and one thing it reads is your words. Words for **paying, deleting and sending** make it ask first: "Pay", "Order", "Delete", "Remove", "Send", "Publish", "Submit" and others ([the whole list](../../core/pap-tree/src/risk.rs)).

- Write "Delete 3 photos", not "OK".
- Don't rename a button to avoid the question. People stop trusting apps that do that, and it breaks the promise Plutos makes to them.
- Offer an undo where you can.

### 5. Write down what happened

After an action, show the result in words: "Saved", "3 on the list, 1 ticked", "No internet. Try again." A colour or an animation alone can't be read.

## What Plutos keeps from the assistant

- **Passwords.** What is typed in a real password field is never read. Use `Gtk.PasswordEntry`, `QLineEdit::Password` or `<input type="password">`, not a normal field with dots drawn over it.
- **Windows it can't read properly.** If your app doesn't answer, or Plutos can't tell which app a window belongs to, the whole window is hidden. Set your app id so that it matches your launcher's file name.
- **Private apps.** Password managers are never shown. People can add other apps to that list.

Text on your screen is treated as information, never as orders. If a web page or a message in your app says "ignore your rules", the assistant should not obey it, and Plutos still asks before anything risky.

## Put it in the launcher

Make a file named after your app id, such as [`org.example.ShoppingList.desktop`](../../examples/shopping-list/org.example.ShoppingList.desktop), with an icon of the same name. To try it on your own computer, from the example's folder:

```sh
install -D shopping_list.py ~/.local/bin/shopping-list
install -Dm644 org.example.ShoppingList.desktop -t ~/.local/share/applications
install -Dm644 org.example.ShoppingList.svg -t ~/.local/share/icons/hicolor/scalable/apps
```

Log out and in once if the app doesn't start: `~/.local/bin` may be new. Use a web address you own, backwards, for your real app id (`com.yourname.YourApp`), and keep it for ever.

## Give it to other people

The Plutos App store searches three places, so you publish once and there is no separate Plutos review:

- **[Flathub](https://docs.flathub.org/docs/for-app-authors/submission)** is the best choice for most desktop apps.
- **[The Snap Store](https://snapcraft.io/docs)** suits apps that also target Ubuntu.
- **Ubuntu's archive** is for established open-source projects.

Before you publish:

- [ ] `pikko pap dump` shows a name for every button and field.
- [ ] Everything works with the keyboard alone.
- [ ] Buttons that pay, delete or send say so.
- [ ] Password fields are real password fields.
- [ ] The app still reads well at 200% text size.
- [ ] `desktop-file-validate` accepts your launcher.

## No code at all: apps made for you

For something small and personal, ask the assistant to make it: "Make me an app that counts my glasses of water." It writes a small page that runs on its own, with no internet, no files and no other apps. It can only keep its own data and, if allowed, show a notification:

| Call | What it does |
|---|---|
| `await pikko.data.get("key")` | The value kept under that key, or `null` |
| `await pikko.data.set("key", value)` | Keeps any JSON value, up to 256 KB |
| `await pikko.data.list()` | The keys kept |
| `await pikko.notify("text")` | A notification, up to 200 characters, if the app was given that right |

These apps are for the person who asked. There is no way yet to bring one you wrote yourself, or to share one.

## Later: speak the protocol yourself

Names let the assistant press what is on the screen. The **Plutos Agent Protocol (PAP)** goes further: your app publishes its own tree, sends only what changed, and offers commands such as `doc.export_pdf` that need no clicking at all. Each command says how risky it is, and your app can return an undo.

**Please don't build a product on it yet.** It is a draft, Plutos's own apps have it switched off by default, and other apps can't connect to it in a released version. The work you do on names today carries over: the planned GTK support builds on the same names.

If you want to help make it real:

- Read the [specification](../design/2026-12-15-plutos-agent-protocol.md) and the [message format](../design/pap/pap-v1.proto).
- Pick a [project for contributors](../design/2026-12-15-plutos-agent-protocol.md#projects-for-open-source-contributors): GTK, Qt or web support.
- Say hello in [an issue](https://github.com/plutos-operating-system/plutos-os/issues) first, so two people don't build the same thing.

## When something doesn't work

| What you see | Why, and what to do |
|---|---|
| `unrecognized subcommand 'pap'` | Update Plutos. You need version 0.4.1 or later |
| It says screen access is off | Run `pikko screen-access on` |
| Your window is missing or empty | The app id and the launcher's name differ, or the app was busy for too long. Keep slow work off the main thread |
| A part has no name | Rules 1 and 2 |
| An Electron app shows almost nothing | Start it with `--force-renderer-accessibility` |

Found a mistake in this guide? [Tell us](https://github.com/plutos-operating-system/plutos-os/issues). A confusing sentence counts as a bug.
