# ToDo-App

A Simple Desktop ToDo-App written in Rust.

## Features

- **ToDos** with Priority, Status, Date/Time, Labels, Sub-Tasks and Notes
- **Quick Add** Automatically Fills in Everything You Specify
- **Undo Toasts** for Deleting, Moving and Clearing ToDos
- **Global Hotkey** that Toggles the Window for Quick Access
- **System Tray Icon** with Auto-Start and Always-on-Top

## Quick Add

Type into the Quick-Add Bar. Any Word that starts with `!`, `#` or `@` is treated as a Token — provided it has a Space on both Sides and no Spaces inside it. Everything that is not recognized as a Token becomes a Part of the ToDo's Title.

### Priority: `!<priority>`

Sets the Priority of the ToDo. <br>
If multiple Valid Tokens appear, only the Last Valid One is used.

| Token          | Priority |
|:--------------|:--------|
| `!hi`, `!high` | high     |
| `!med`, `!medium` | medium |
| `!lo`, `!low`  | low      |

### Labels: `#<label>`

Adds Labels to the ToDo. <br>
Repeatable, Add as many as you Like.

| Token           | Result                         |
|:---------------|:------------------------------|
| `#Work`         | Label `Work`                   |
| `#Work #Urgent` | Label `Work` and `Urgent`      |

### Date & Time: `@<date>|<time>`

Sets the Date and Time of the ToDo. <br>
If multiple Valid Tokens appear, only the Last Valid One is used.

Dates can be specified in the following Formats:

| Token    | Meaning      |
| :--------| :------------|
| `@08`         | 8th of the Current Month |
| `@05-08`       | 8th May of the Current Year |
| `@2026-05-08` | 8th May 2026              |

Times can be specified in the following Formats:

| Token    | Meaning      |
| :--------| :------------|
| `@2PM`   | 2PM Today  |
| `@2:30PM` | 2:30PM Today |
| `@14:00`  | 2PM Today  |
| `@14:30`  | 2:30PM Today  |

Combined Dates and Times can be specified in the following Formats:

| Token    | Meaning      |
| :--------| :------------|
| `@05-08\|2PM`        | 8th May of the Current Year at 2PM                          |
| `@2026-05-08\|14:30` | 8th May 2026 at 2:30PM                   |

Relative Dates and Times can be specified in the following Formats:

| Token    | Meaning      |
| :--------| :------------|
| `@20m`        | 20 Minutes from Now                              |
| `@5h20m`        | 5 Hours and 20 Minutes from Now                              |
| `@2d5h20m`        | 2 Days, 5 Hours and 20 Minutes from Now                              |
| `@1w2d5h20m` | 1 Week, 2 Days, 5 Hours and 20 Minutes from Now |

Combined Relative Dates and Times can be specified in the following Formats:

| Token    | Meaning      |
| :--------| :------------|
| `@5h20m\|2PM`   | 5h20m from Now → 2PM on that Day     |
| `@1w2d5h20m\|14:30`   | 1w2d5h20m from Now → 2:30PM on that Day     |

<sub> * All Numbers can be Specified with and without leading Zeros! </sub>

## Building

The GUI Targets Windows and needs Rust Installed.

```bash
cargo build --release     # Release
cargo build               # Debug
```

The release binary is `target/release/ToDo-App.exe`.

## Data

ToDos are Stored in `%APPDATA%\ToDo-App\todo.json`, with Automatic Backups before every Save.
Unknown Fields, Missing Values and Array Order are Preserved, a File that cannot be Read is never Overwritten.