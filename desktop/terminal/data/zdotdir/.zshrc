# Pikko Terminal: load the person's .zshrc, then report the working
# directory (OSC 7) until the shell integration (Task 18) replaces this file.
[ -r "${PIKKO_USER_ZDOTDIR:-$HOME}/.zshrc" ] && . "${PIKKO_USER_ZDOTDIR:-$HOME}/.zshrc"
__pikko_osc7() {
  emulate -L zsh
  local LC_ALL=C out="" c i
  for ((i = 1; i <= ${#PWD}; i++)); do
    c="${PWD[i]}"
    case "$c" in
      [a-zA-Z0-9/._~-]) out+="$c" ;;
      *) out+="$(printf '%%%02X' "'$c")" ;;
    esac
  done
  printf '\033]7;file://%s%s\a' "${HOST:-localhost}" "$out"
}
autoload -Uz add-zsh-hook
add-zsh-hook precmd __pikko_osc7
