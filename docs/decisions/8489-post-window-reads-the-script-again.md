## #8489 - the Post window shows a changed post script before it writes

**Chosen.** A press of Post or Apply reads the declared settings of the
script again. When they are not the ones that the window shows, nothing is
applied and nothing is written. The window loads the new settings, names
those that changed, and asks for a second press. A value that the user set in
this window stays where the setting still takes the same kind of value. A
script that cannot be read any more is said so, and the settings on screen
stay.

**Why.** A setting at its default is not stored as a choice. So the post took
the default that was in the file at that time, and the window showed the old
one.

**Dropped.**
- To store each shown value as a choice: the project would then hold all the
  settings, and a later change of a shop default would never reach it.
- To read the file on each frame: it is work for a change that is rare, and
  the values would change under the hand of the user.

**Not covered.** A change of the script that leaves its declared settings as
they are: the window shows nothing of it. A change between the check and the
read of the post itself, a moment later.

**Cost to change later.** Low: `egui_app/post_dialog/reload.rs`.
