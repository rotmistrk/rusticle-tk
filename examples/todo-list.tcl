#!/usr/bin/env rusticle-tk
# todo-list.tcl — add/remove items with input + list

set win [window create "TODO List"]

context app {
    set items {}
}

set todo [list create]
set inp [input create]
set status [statusbar create]

window add $win $inp -side top -height 1
window add $win $status -side bottom -height 1
window add $win $todo -side fill

statusbar left $status "Enter: add  d: delete  Ctrl-Q: quit"

proc refresh {} {
    list set-items $todo $app::items
    set n [llength $app::items]
    statusbar right $status "$n items"
}

proc add-task {text} {
    if {$text == ""} { return }
    lappend app::items $text
    refresh
    input clear $inp
}

proc delete-selected {} {
    set idx [list index $todo]
    set app::items [lreplace $app::items $idx $idx]
    refresh
}

input on-submit $inp add-task
bind d { delete-selected }
bind Ctrl-Q { app quit }

# Seed with sample items
lappend app::items "Buy groceries"
lappend app::items "Write rusticle-tk demos"
lappend app::items "Review pull request"
refresh

app run
