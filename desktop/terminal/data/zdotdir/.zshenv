# Pikko Terminal: zsh reads the person's own files from where ZDOTDIR was.
[ -r "${PIKKO_USER_ZDOTDIR:-$HOME}/.zshenv" ] && . "${PIKKO_USER_ZDOTDIR:-$HOME}/.zshenv"
