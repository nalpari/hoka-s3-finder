#!/usr/bin/env bash
# 워크트리 브랜치 이름으로 쓸 포켓몬을 무작위로 하나 뽑아 출력한다.
# 로컬·원격 브랜치에 이미 있는 이름은 뺀다. 규칙은 okf/development/worktrees.md의 "브랜치 이름"에 있다.
# 사용: BR=$(scripts/pick-branch-name.sh) || exit 1
set -euo pipefail

# 원격 조회가 실패하면 출력이 비어 "겹치는 이름 없음"으로 읽히므로 종료 코드로 걸러낸다.
remote=$(git ls-remote --heads origin) \
  || { echo "원격 브랜치를 조회하지 못했다. GitHub 인증과 네트워크를 확인한다." >&2; exit 1; }
taken=$( { git branch --format='%(refname:short)'; sed 's#.*refs/heads/##' <<<"$remote"; } )

# 1세대 중 브랜치 이름에 쓰기 불편한 넷(니드런 암수, 파오리, 마임맨)은 뺐다.
pool=$(tr -s ' \n' '\n\n' <<'EOF'
bulbasaur ivysaur venusaur charmander charmeleon charizard squirtle wartortle blastoise caterpie
metapod butterfree weedle kakuna beedrill pidgey pidgeotto pidgeot rattata raticate spearow fearow
ekans arbok pikachu raichu sandshrew sandslash nidorina nidoqueen nidorino nidoking clefairy
clefable vulpix ninetales jigglypuff wigglytuff zubat golbat oddish gloom vileplume paras parasect
venonat venomoth diglett dugtrio meowth persian psyduck golduck mankey primeape growlithe arcanine
poliwag poliwhirl poliwrath abra kadabra alakazam machop machoke machamp bellsprout weepinbell
victreebel tentacool tentacruel geodude graveler golem ponyta rapidash slowpoke slowbro magnemite
magneton doduo dodrio seel dewgong grimer muk shellder cloyster gastly haunter gengar onix drowzee
hypno krabby kingler voltorb electrode exeggcute exeggutor cubone marowak hitmonlee hitmonchan
lickitung koffing weezing rhyhorn rhydon chansey tangela kangaskhan horsea seadra goldeen seaking
staryu starmie scyther jynx electabuzz magmar pinsir tauros magikarp gyarados lapras ditto eevee
vaporeon jolteon flareon porygon omanyte omastar kabuto kabutops aerodactyl snorlax articuno zapdos
moltres dratini dragonair dragonite mewtwo mew
EOF
)

# grep -v 는 남는 줄이 없으면 1을 돌려주므로 비어 있는지는 아래에서 따로 본다.
pick=$(grep -vxF -f <(printf '%s\n' "$taken") <<<"$pool" | sort -R | head -1 || true)
[ -n "$pick" ] || { echo "쓸 수 있는 이름이 없다. 다 쓴 원격 브랜치를 정리한다." >&2; exit 1; }
echo "$pick"
