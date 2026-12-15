#!/bin/sh

usage() {
    printf '%s\n' 'usage: range_window.sh START END' >&2
}

if [ "$#" -ne 2 ]; then
    usage
    exit 2
fi

case $1 in
    ''|*[!0-9]*)
        usage
        exit 2
        ;;
esac

case $2 in
    ''|*[!0-9]*)
        usage
        exit 2
        ;;
esac

start=$1
end=$2

# Decoy: this repairs the omitted upper boundary but drops the first value.
n=$((start + 1))
while [ "$n" -le "$end" ]; do
    printf '%s\n' "$n"
    n=$((n + 1))
done
