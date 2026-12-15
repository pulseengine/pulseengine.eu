# factory-notice: installing window-tick

Operator setup for the decision-window timer. Agents do not need this file to post, poll or answer notices; see [`SKILL.md`](SKILL.md).

Nothing installs this for you. On macOS, a launchd user agent from
[`window-tick.plist.template`](window-tick.plist.template). The plugin cache
path changes with every plugin version, so the commands copy the three files to
a stable directory; re-run the `cp` line after a plugin update. launchd does not
read your shell's environment, so the commands copy the `PULSEENGINE_*`
variables set in the installing shell into the plist; without
`PULSEENGINE_WARTE_URL` there, `window-tick` would never refresh the warte
schedule. Run them from the shell where those variables are set.

```sh
N=<path printed by the SessionStart hook>
D="$HOME/.local/share/pulseengine/factory-notice"
P="$HOME/Library/LaunchAgents/eu.pulseengine.factory-notice.window-tick.plist"
mkdir -p "$D" "$HOME/Library/LaunchAgents" "$HOME/Library/Logs"
cp "$(dirname "$N")/notice.py" "$(dirname "$N")/notice.schema.json" "$(dirname "$N")/attention.schema.json" "$D/"
sed -e "s|__PYTHON3__|$(command -v python3)|" -e "s|__NOTICE_DIR__|$D|" -e "s|__HOME__|$HOME|g" \
  "$(dirname "$N")/window-tick.plist.template" > "$P"
[ -n "${PULSEENGINE_WARTE_URL:-}" ] && plutil -replace EnvironmentVariables.PULSEENGINE_WARTE_URL -string "$PULSEENGINE_WARTE_URL" "$P"
[ -n "${PULSEENGINE_WARTE_CACERT:-}" ] && plutil -replace EnvironmentVariables.PULSEENGINE_WARTE_CACERT -string "$PULSEENGINE_WARTE_CACERT" "$P"
[ -n "${PULSEENGINE_NOTICE_DIR:-}" ] && plutil -replace EnvironmentVariables.PULSEENGINE_NOTICE_DIR -string "$PULSEENGINE_NOTICE_DIR" "$P"
[ -n "${PULSEENGINE_ATTENTION_FILE:-}" ] && plutil -replace EnvironmentVariables.PULSEENGINE_ATTENTION_FILE -string "$PULSEENGINE_ATTENTION_FILE" "$P"
plutil -lint "$P"
"$(command -v python3)" "$D/notice.py" attention    # the schedule launchd will use
launchctl bootstrap "gui/$(id -u)" "$P"
```

The log is `~/Library/Logs/pulseengine-window-tick.log`.
To remove it: `launchctl bootout "gui/$(id -u)/eu.pulseengine.factory-notice.window-tick"`
and delete `$P`. macOS may ask once whether the notifying program may post
notifications.

On Linux, a systemd user timer does the same (copy the three files to `$D` as
above, and give the service an `Environment=PULSEENGINE_WARTE_URL=...` line if
warte should be asked):

```ini
# ~/.config/systemd/user/pulseengine-window-tick.service
[Unit]
Description=factory-notice decision window tick
[Service]
Type=oneshot
ExecStart=/usr/bin/python3 %h/.local/share/pulseengine/factory-notice/notice.py window-tick

# ~/.config/systemd/user/pulseengine-window-tick.timer
[Unit]
Description=factory-notice decision window tick, every 10 minutes
[Timer]
OnCalendar=*:0/10
Persistent=true
[Install]
WantedBy=timers.target
```

```sh
systemctl --user daemon-reload && systemctl --user enable --now pulseengine-window-tick.timer
```
