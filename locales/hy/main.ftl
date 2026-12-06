# Needs native-speaker review before 1.0

### Aria UI strings: Eastern Armenian.
### Translation of locales/en/main.ftl: keep the same message ids and placeables.

## Navigation: sidebar entries, page headings and history buttons

nav-home = Գլխավոր
nav-search = Որոնում
nav-library = Իմ գրադարանը
nav-liked = Հավանած երգեր
nav-playlists = Երգացանկեր
nav-albums = Ալբոմներ
nav-artists = Կատարողներ
nav-local = Տեղային ֆայլեր
nav-settings = Կարգավորումներ
nav-back = Հետ
nav-forward = Առաջ

## Empty states

# $phase (Number) - the roadmap phase that delivers the page, e.g. 2
empty-phase-pending = Հասանելի կլինի { $phase }-րդ փուլում
empty-nothing-playing = Ոչինչ չի նվագարկվում
empty-right-panel = Հերթը դատարկ է

## Player controls (tooltips)

player-play = Նվագարկել
player-previous = Նախորդ երգը
player-next = Հաջորդ երգը
player-volume = Ձայնի ուժգնություն
player-devices = Սարքեր
player-queue = Հերթ
player-lyrics = Երգի բառեր
player-pause = Դադար
player-shuffle = Խառնել
player-repeat-off = Կրկնություն՝ անջատված
player-repeat-all = Կրկնություն՝ բոլորը
player-repeat-one = Կրկնություն՝ մեկ երգ
player-mute = Անջատել ձայնը
player-unmute = Միացնել ձայնը
player-seek = Հետ կամ առաջ տալ
player-opened-no-heart = Բացվել է ձեր գրադարանից դուրս, ուստի սիրտ չունի։ Ավելացրեք դրա պանակը Կարգավորումներում՝ Գրադարան բաժնում, որպեսզի պահեք այն։
drop-hint = Բաց թողեք՝ նվագելու համար։ Պանակները կավելացվեն գրադարանին։
player-sleep = Քնի ժամաչափ
player-sleep-15 = 15 րոպե
player-sleep-30 = 30 րոպե
player-sleep-45 = 45 րոպե
player-sleep-60 = 1 ժամ
player-sleep-90 = 1 ժամ 30 րոպե
player-sleep-end-of-track = Այս երգից հետո
player-sleep-off = Անջատել
# $minutes (Number) - whole minutes until the sleep timer pauses the music, rounded up
player-sleep-left = մնաց { $minutes } րոպե
sleep-timer-done = Քնի ժամաչափը դադարեցրեց երաժշտությունը։
player-unknown-title = Անհայտ վերնագիր
# $phase (Number) - the roadmap phase that delivers the control, e.g. 2
player-coming-in = Կհայտնվի { $phase }-րդ փուլում

## Queue panel

queue-now-playing = Հիմա նվագում է
queue-next-user = Հերթում հաջորդը
queue-next-list = Հաջորդը ցանկից
queue-clear = Մաքրել հերթը
# $title - the track's title
queue-remove = Հեռացնել հերթից՝ { $title }

## Settings page

settings-general = Ընդհանուր
settings-language = Լեզու
settings-language-system = Ըստ համակարգի
settings-theme = Թեմա
settings-theme-dark = Մուգ
settings-theme-light = Բաց
settings-theme-system = Ըստ համակարգի
settings-accent-dark = Մուգ թեմայի շեշտադրման գույն
settings-accent-light = Բաց թեմայի շեշտադրման գույն
settings-accent-reset = Վերակայել
settings-minimize-to-tray = Ծալել համակարգային սկուտեղում
settings-minimize-to-tray-hint = Ծալված պատուհանը թաքնվում է համակարգային սկուտեղում, այլ ոչ թե առաջադրանքների վահանակում։ Linux-ում դրա համար պետք է աշխատասեղան, որը ցույց է տալիս սկուտեղի պատկերակները. Aria-ն նորից գործարկելը կվերադարձնի պատուհանը։
settings-close-to-tray = Փակել համակարգային սկուտեղում
settings-close-to-tray-hint = Պատուհանի փակման կոճակը թաքցնում է Aria-ն սկուտեղում, իսկ երաժշտությունը շարունակում է հնչել։ Դուրս գալ կարելի է սկուտեղի պատկերակի ընտրացանկից։ Linux-ում դրա համար պետք է աշխատասեղան, որը ցույց է տալիս սկուտեղի պատկերակները (ոչ Wayland-ում, որտեղ փակման կոճակը դեռ փակում է Aria-ն). Aria-ն նորից գործարկելը կվերադարձնի պատուհանը։
settings-start-with-system = Գործարկել համակարգի հետ
settings-start-with-system-hint = Aria-ն գործարկվում է մուտք գործելիս և սպասում է սկուտեղում՝ ոչինչ չնվագարկելով, մինչև չխնդրեք։ Որտեղ սկուտեղում սպասել հնարավոր չէ, այն գործարկվում է ծալված։
settings-notify-track = Ծանուցել երգը փոխվելիս
settings-notify-track-hint = Քանի դեռ Aria-ն ետին պլանում է, անձայն ծանուցումը ցույց է տալիս յուրաքանչյուր նոր երգ։
lyrics-title = Բառեր
lyrics-nothing-playing = Բառերը կհայտնվեն այստեղ, երբ երգը նվագի։
lyrics-looking = Բառերը փնտրվում են…
lyrics-not-found = Այս երգի բառերը չգտնվեցին։
lyrics-instrumental = Գործիքային
lyrics-online-offer = Այս երգը իր բառերը չունի։ Aria-ն կարող է դրանք փնտրել LRCLIB-ում՝ բառերի անվճար բազայում. lrclib.net կուղարկվեն անունը, կատարողը, ալբոմը և տևողությունը։ Կոճակը միացնում է «Բառերը փնտրել համացանցում» կարգավորումը՝ բոլոր հաջորդ երգերի համար։
lyrics-online-button = Փնտրել LRCLIB-ում
lyrics-failed = Չհաջողվեց կապվել LRCLIB-ի հետ։
lyrics-retry = Կրկին փորձել
lyrics-from-lrclib = Բառերը՝ LRCLIB-ից
settings-lyrics-online = Բառերը փնտրել համացանցում
settings-lyrics-online-hint = Իր բառերը չունեցող երգերի համար Aria-ն դիմում է LRCLIB-ին (lrclib.net)՝ ուղարկելով անունը, կատարողը, ալբոմը և տևողությունը։
settings-cat-general = Ընդհանուր
settings-cat-appearance = Տեսք
settings-cat-playback = Նվագարկում
settings-cat-equalizer = Հավասարարիչ
settings-cat-lyrics = Բառեր
settings-cat-library = Գրադարան
settings-cat-soundboard = Ձայնային վահանակ
settings-cat-spotify = Spotify
settings-cat-updates = Թարմացումներ
settings-cat-advanced = Լրացուցիչ
settings-cat-about = Ծրագրի մասին
scheme-custom = Անհատական
custom-editing-dark = Այժմ փոխվում են մուգ թեմայի գույները. փոխեք թեման՝ բացը փոխելու համար։
custom-editing-light = Այժմ փոխվում են բաց թեմայի գույները. փոխեք թեման՝ մուգը փոխելու համար։
custom-start-from = Սկսել
custom-choose = Ընտրեք սխեմա
custom-bg = Ֆոն
custom-surface = Վահանակներ
custom-raised = Ընտրացանկեր և պատուհաններ
custom-border = Եզրեր
custom-text = Տեքստ
custom-muted = Խամրած տեքստ
custom-accent = Շեշտ
custom-danger = Սխալներ
custom-hard-to-read = Այս գույներով որոշ տեքստ կարող է դժվար ընթեռնելի լինել։
settings-ui-scale = Ինտերֆեյսի չափ
settings-background = Ֆոնային նկար
settings-background-choose = Ընտրել…
settings-background-remove = Հեռացնել
settings-background-dim = Մգեցում
settings-background-full-screen = Նաև լիաէկրան ձայնապնակի հետևում
notice-background-failed = Չհաջողվեց օգտագործել այդ նկարը։
settings-record = Ձայնապնակ
custom-new = Նոր սխեմա…
custom-new-name = Իմ սխեմա { $number }
skin-import = Ներմուծել Winamp-ի սքին…
notice-skin-failed = Չհաջողվեց կարդալ գույները այդ Winamp սքինից։
custom-name = Անուն
custom-delete = Ջնջել սխեման
queue-shuffle = Խառնել
queue-play = Նվագել «{ $title }» հիմա
settings-scheme = Գունային սխեմա
scheme-teal = Փիրուզ
scheme-midnight = Կեսգիշեր
scheme-forest = Անտառ
scheme-sunset = Մայրամուտ
scheme-rose = Վարդ
scheme-graphite = Գրաֆիտ
settings-visualizer = Վիզուալիզատոր լիաէկրան ռեժիմում
settings-visualizer-hint = Լիաէկրան ձայնապնակի ներքևի գծերը շարժվում են Aria-ի նվագած երաժշտության հետ (ոչ Spotify-ի)։
settings-equalizer = Հավասարարիչ
settings-equalizer-on = Միացնել հավասարարիչը
settings-equalizer-hint = Փոխում է Aria-ի սեփական նվագարկման ձայնը, ոչ Spotify-ինը։ Անջատված վիճակում երաժշտությունը նվագում է անփոփոխ։
settings-equalizer-preset = Նախադրված
settings-equalizer-preamp = Նախաուժեղացում
settings-equalizer-reset = Զրոյացնել
eq-preset-custom = Անհատական
eq-preset-flat = Հարթ
eq-preset-bass = Ավելի շատ բաս
eq-preset-treble = Ավելի շատ բարձր
eq-preset-vocal = Վոկալ
eq-preset-rock = Ռոք
eq-preset-pop = Փոփ
eq-preset-jazz = Ջազ
eq-preset-classical = Դասական
eq-preset-electronic = Էլեկտրոնային
notice-autostart-failed = Չհաջողվեց փոխել Aria-ի գործարկումը համակարգի հետ։
tray-show = Ցույց տալ Aria-ն
tray-hide = Թաքցնել Aria-ն
tray-play = Նվագարկել
tray-pause = Դադար
tray-next = Հաջորդ երգը
tray-previous = Նախորդ երգը
tray-quit = Դուրս գալ Aria-ից
tray-popup-show = Բացել Aria-ն
tray-popup-nothing = Ոչինչ չի նվագում
settings-playback = Նվագարկում
settings-output-device = Ելքային սարք
settings-device-system-default = Համակարգի լռելյայն
settings-device-unavailable = Անհասանելի սարք
settings-gapless = Անընդմեջ նվագարկում
settings-crossfade = Սահուն անցում
settings-crossfade-off = Անջատված
settings-crossfade-hint = Յուրաքանչյուր երգ սահուն անցնում է հաջորդին՝ ձեր երաժշտության համար (ոչ Spotify)։ Անջատված՝ երգերը միանում են ինչպես վերևում։
settings-watch-folders = Հետևել պանակների փոփոխություններին
settings-watch-folders-hint = Այս պանակներում ավելացված, հեռացված կամ փոփոխված երաժշտությունը կհայտնվի ինքնաբերաբար՝ պատճենումն ավարտվելուց մի քանի վայրկյան անց։ Որոշ ցանցային պանակներ չեն հայտնում փոփոխությունների մասին․ դրանց համար օգտագործեք «Նորից սկանավորել»։
settings-replay-gain = Ձայնի հավասարեցում (ReplayGain)
settings-replay-gain-off = Անջատված
settings-replay-gain-track = Ըստ երգի
settings-replay-gain-album = Ըստ ալբոմի
settings-replay-gain-hint = Երգերը հնչում են հավասար բարձրությամբ՝ ըստ ֆայլերի ReplayGain պիտակների, և երբեք ավելի բարձր, քան հնարավոր է առանց աղավաղման։ Առանց այդ պիտակների ֆայլերը հնչում են այնպես, ինչպես կան։ Գործում է հաջորդ երգից, և հավասարեցված երգն այլևս bit-perfect չէ։
settings-back-up = Պահուստային պատճեն…
settings-restore = Վերականգնել…
settings-backup-hint = Պատճենում են ձեր պանակները, երգերի պիտակները, ընտրյալները, երգացանկերը, պատմությունը, ձայները և կարգավորումները, բայց ոչ երաժշտությունը․ ֆայլերը մնում են իրենց տեղում։ Վերականգնումը կատարվում է Aria-ի հաջորդ մեկնարկին, իսկ ընթացիկ գրադարանը պահվում է կողքին։
# $name (String) - the backup folder's name, e.g. Aria backup 2026-11-20 14.05
backup-done = Պահուստային պատճենը պահվեց { $name } պանակում։
backup-failed = Չհաջողվեց ստեղծել պահուստային պատճեն։
restore-staged = Պատճենը պատրաստ է։ Փակեք Aria-ն և նորից գործարկեք՝ այն վերականգնելու համար։
restore-not-a-backup = Այս պանակում Aria-ի պահուստային պատճեն չկա։ Ընտրեք ամսաթվով «Aria backup» պանակը։
restore-newer = Այս պատճենը ստեղծել է Aria-ի ավելի նոր տարբերակը, և այս տարբերակը չի կարող այն վերականգնել։
restore-failed = Չհաջողվեց վերականգնել պահուստային պատճենը։
restore-done = Վերականգնվեց պահուստային պատճենից։ Նախկին գրադարանը պահված է կողքին՝ «library.db.before-restore» անունով։
playlist-import = Ներմուծել…
playlist-export = Արտահանել…
# $name (String) - the playlist's name; $count (Number) - how many entries it got
playlist-imported = { $count ->
    [one] Ստեղծվեց { $name } երգացանկը՝ { $count } գրառումով։
   *[other] Ստեղծվեց { $name } երգացանկը՝ { $count } գրառումով։
}
playlist-import-empty = Այս երգացանկի ֆայլում ոչ մի ֆայլ չկա։
# $name (String) - the playlist's name
playlist-exported = { $name } երգացանկը պահվեց։
playlist-file-failed = Չհաջողվեց կարդալ կամ գրել երգացանկի ֆայլը։
settings-updates = Թարմացումներ
settings-media-controls = Ցուցադրել համակարգի մեդիա կառավարման մեջ
settings-media-controls-hint = Մեդիա ստեղները, ականջակալի կոճակները և համակարգի մեդիա վահանակը կառավարում են Aria-ն և ցույց տալիս, թե ինչ է հնչում։
settings-check-updates = Ստուգել թարմացումները
settings-check-updates-hint = Հիմա GitHub-ին հարցնում է՝ արդյոք Aria-ի նոր տարբերակ կա։
update-card-title = Ստանա՞լ Aria-ի թարմացումները
update-card-body = Օրը մեկ անգամ Aria-ն կարող է GitHub-ին հարցնել՝ արդյոք նոր տարբերակ է թողարկվել, և ներբեռնել այն ձեզ համար։ GitHub-ը տեսնում է ձեր համակարգչի IP հասցեն, ուրիշ ոչինչ չի ուղարկվում։
update-card-on = Միացնել
update-card-later = Ոչ հիմա
settings-update-auto = Ինքնաշխատ ստուգել թարմացումները
settings-update-auto-hint = Օրը մեկ անգամ Aria-ն GitHub-ին հարցնում է իր վերջին թողարկման մասին։ GitHub-ը տեսնում է ձեր IP հասցեն, ուրիշ ոչինչ չի ուղարկվում։
update-idle = Դեռ չի ստուգվել
update-checking = Ստուգվում է…
update-up-to-date = Aria-ն վերջին տարբերակն է
update-downloading = Ներբեռնվում է { $version }… { $percent }%
update-ready = Aria { $version }-ը պատրաստ է
update-restart = Վերագործարկել և թարմացնել
update-available = Թողարկվել է Aria { $version }
update-open-page = Բացել թողարկման էջը
update-not-ready = Aria { $version }-ը դեռ հրապարակվում է
update-failed = Չհաջողվեց ստուգել. { $reason }
update-reason-offline = GitHub-ի հետ կապ չկա
update-reason-busy = GitHub-ը հիմա զբաղված է, փորձեք ավելի ուշ
update-reason-answer = GitHub-ի պատասխանն անհասկանալի է
update-reason-too-big = ներբեռնումը չափազանց մեծ է
update-reason-checksum = ներբեռնումը չհամընկավ իր ստուգիչ գումարին
update-reason-signature = թարմացումը ստորագրված չէ Aria-ի բանալիով
update-reason-disk = այն չհաջողվեց պահել այս համակարգչում
notice-update-ready = Aria { $version }-ը ներբեռնված է։ Սեղմեք «Վերագործարկել և թարմացնել», երբ հարմար լինի։
notice-update-broken = Ներբեռնված թարմացումը վնասված էր և ջնջվել է։
settings-history = Պահել նվագարկման պատմությունը
settings-history-hint = Պատմությունը մնում է միայն այս համակարգչում։
settings-library = Գրադարան
settings-folders-empty = Պանակներ դեռ չկան։ Ավելացրեք ձեր երաժշտության պանակը։
settings-folder-unavailable = Անհասանելի է
settings-remove = Հեռացնել
settings-remove-named = Հեռացնել { $folder }
settings-remove-folder-title = Հեռացնե՞լ այս պանակը
settings-remove-folder-body = Պանակը կհեռացվի գրադարանից։ Դրա ֆայլերը կմնան սկավառակի վրա։
settings-clear-artwork = Մաքրել շապիկների քեշը
settings-clear-artwork-title = Մաքրե՞լ շապիկների քեշը
settings-clear-artwork-body = Պահված շապիկները կջնջվեն։ Դրանք կստեղծվեն նորից գրադարանի հաջորդ սկանավորման ժամանակ։
settings-history-clear = Մաքրել նվագարկման պատմությունը
settings-history-clear-confirm = Մաքրե՞լ նվագարկման պատմությունը
settings-history-clear-body = «Վերջերս նվագարկված» ցանկը կդատարկվի։ Ընտրանին և նվագացանկերը կմնան։ Սա հնարավոր չէ չեղարկել։
settings-advanced = Լրացուցիչ
settings-log-level = Մատյանավորման մակարդակ
settings-log-level-error = Սխալներ
settings-log-level-warn = Զգուշացումներ
settings-log-level-info = Տեղեկություններ
settings-log-level-debug = Վրիպազերծում
settings-log-level-trace = Հետագծում
settings-open-config = Բացել կարգավորումների պանակը
settings-open-logs = Բացել մատյանների պանակը
settings-reset = Վերակայել կարգավորումները
settings-reset-confirm-title = Վերակայե՞լ բոլոր կարգավորումները
settings-reset-confirm-body = Բոլոր կարգավորումները կվերադառնան լռելյայն արժեքներին։ Այս գործողությունը հնարավոր չէ հետարկել։
settings-cancel = Չեղարկել
settings-confirm = Հաստատել
settings-about = Ծրագրի մասին
settings-version = Տարբերակ
settings-license = Լիցենզիա
settings-third-party = Երրորդ կողմի բաղադրիչների լիցենզիաները նշված են THIRD_PARTY_NOTICES.md ֆայլում
settings-guide = Օգտագործողի ուղեցույց

## Notices (toasts)

notice-settings-recovered = Չհաջողվեց կարդալ կարգավորումների ֆայլը, ուստի վերականգնվել են լռելյայն արժեքները։ Հին ֆայլի պահուստային պատճենը պահպանվել է։
notice-settings-readonly = Կարգավորումների ֆայլը հասանելի չէ, ուստի օգտագործվում են լռելյայն արժեքները։ Փոփոխությունները կարող են չպահպանվել։
notice-settings-save-failed = Չհաջողվեց պահպանել կարգավորումները։ Նոր փորձ կկատարվի հաջորդ փոփոխության ժամանակ։
notice-open-folder-failed = Չհաջողվեց բացել պանակը։
notice-pick-folder-failed = Չհաջողվեց բացել պանակի ընտրությունը։
notice-pick-sounds-failed = Չհաջողվեց բացել ֆայլերի ընտրությունը։
notice-dismiss = Փակել

## Library notices (toasts)

# $count (Number) - how many files and folders the scan could not read
library-scan-skipped = { $count ->
    [one] Չհաջողվեց կարդալ { $count } ֆայլ կամ պանակ, և այն բաց է թողնվել։
   *[other] Չհաջողվեց կարդալ { $count } ֆայլ կամ պանակ, և դրանք բաց են թողնվել։
}
# $count (Number) - how many of the files opened were skipped
open-skipped = { $count ->
    [one] { $count } ֆայլ բաց է թողնվել. Aria-ն չի նվագում այդ ձևաչափը, կամ չհաջողվեց այն կարդալ։
   *[other] { $count } ֆայլ բաց է թողնվել. Aria-ն չի նվագում այդ ձևաչափը, կամ չհաջողվեց դրանք կարդալ։
}
# $folder (String) - the last part of the folder's path, e.g. Music
library-folder-unavailable = { $folder } պանակը հասանելի չէ, կամ դրա բոլոր ֆայլերը տեղափոխվել կամ ջնջվել են։ Երգերը պահպանված են, իսկ պանակը կարող եք հեռացնել Կարգավորումներում։
library-folder-nested = Այս պանակը գտնվում է մի պանակի մեջ, որն արդեն գրադարանում է։
library-folder-duplicate = Այս պանակն արդեն գրադարանում է։
library-recovered = Գրադարանի տվյալների բազան վնասված էր, ուստի ստեղծվել է նորը։ Հին ֆայլը պահպանվել է որպես պահուստային պատճեն։
library-newer = Գրադարանը պահպանվել է Aria-ի ավելի նոր տարբերակով, ուստի այն անջատված է։ Թարմացրեք Aria-ն՝ այն օգտագործելու համար։
library-unavailable = Չհաջողվեց բացել գրադարանը, ուստի այն առայժմ անջատված է։ Aria-ի մնացած գործառույթները շարունակում են աշխատել։
library-action-failed = Գրադարանում սխալ տեղի ունեցավ, և գործողությունը չավարտվեց։ Ձեր երաժշտական ֆայլերը չեն փոխվել։
playlist-name-invalid = Երգացանկի անունը պետք է լինի 1-ից 100 նիշ։
track-favorite = Ավելացնել ընտրանի
track-unfavorite = Հեռացնել ընտրանուց
track-add-to-playlist = Ավելացնել երգացանկին
playlist-new = Նոր երգացանկ…
playlist-name-label = Անուն
playlist-create = Ստեղծել
playlist-rename = Վերանվանել

## Playback notices (toasts)

# $title (String) - the track's title, e.g. Blue in Green
playback-track-failed = Չհաջողվեց նվագարկել «{ $title }» երգը, և այն բաց է թողնվել։
playback-stopped-after-failures = Նվագարկումը դադարեցվել է, քանի որ մի քանի երգ անընդմեջ չհաջողվեց նվագարկել։
playback-device-fallback = Աուդիոսարքը հասանելի չէ, ուստի Aria-ն անցել է մեկ այլ սարքի։
playback-no-device = Հասանելի աուդիոսարք չկա, ուստի նվագարկումը դադարեցված է։
exclusive-unavailable = Բացառիկ ռեժիմն այս սարքում այս պահին հասանելի չէ, ուստի Aria-ն օգտագործում է համակարգային միքսերը։

## Soundboard

sound-name-invalid = Ձայնի անունը պետք է լինի 1-ից 50 նիշ։
sound-limit = Ձայների սահմանաչափը ({ $max }) լրացել է, ուստի որոշ ֆայլեր չեն ավելացվել։
sound-missing = Այս ձայնի ֆայլը չի գտնվել, ուստի ոչինչ չի նվագարկվել։
sound-failed = Չհաջողվեց նվագարկել այս ձայնը։ Երաժշտության վրա դա չի ազդել։
sound-device-failed = Չհաջողվեց օգտագործել ձայների երկրորդ սարքը։
microphone-failed = Չհաջողվեց բացել խոսափողը։ Երաժշտությունն ու ձայները շարունակում են հնչել։
microphone-denied = Համակարգը Aria-ին չտրամադրեց խոսափողը։ Թույլատրեք խոսափողի հասանելիությունը համակարգչային հավելվածների համար՝ համակարգի գաղտնիության կարգավորումներում։
microphone-on = Խոսափողը միացված է
microphone-off = Խոսափողն անջատված է
microphone-needs-device = Խոսափողը զրույց ուղարկելու համար ընտրեք երկրորդ սարքը կարգավորումներում՝ «Ձայնային վահանակ» բաժնում։
microphone-is-cable = Ընտրված խոսափողը վիրտուալ մալուխ է, ուստի այն չբացվեց․ զրույցը կլսեր ինքն իրեն։ Ընտրեք իրական խոսափողը կարգավորումներում։
hotkey-not-allowed = Ստեղների համակցությունը պետք է ներառի Ctrl, Alt կամ Win, եթե դրա ստեղնը F ստեղն կամ թվային բլոկի ստեղն չէ։
hotkey-taken = Ստեղների այս համակցությունն արդեն օգտագործվում է Aria-ում։
hotkey-unavailable = Համակարգը մերժեց ստեղների այս համակցությունը, հավանաբար այն օգտագործում է մեկ այլ ծրագիր։ Այն չի պահպանվել։
# $count (Number) - how many hotkeys the system refused to register
hotkeys-inactive = { $count ->
    [one] { $count } համակցություն չի աշխատում. համակարգը մերժել է այն, հավանաբար այն օգտագործում է մեկ այլ ծրագիր։
   *[other] { $count } համակցություն չի աշխատում. համակարգը մերժել է դրանք, հավանաբար դրանք օգտագործում են այլ ծրագրեր։
}
hotkey-inactive-hint = Համակարգը մերժել է այս համակցությունը, հավանաբար այն օգտագործում է մեկ այլ ծրագիր։ Այժմ այն չի աշխատում։
hotkey-dialog-title = Սահմանել ստեղների համակցություն
hotkey-dialog-hint = Սեղմեք ստեղները միասին։ Escape-ը չեղարկում է, Delete-ը կամ Backspace-ը հեռացնում է համակցությունը։
hotkey-dialog-clear = Հեռացնել
hotkeys-unavailable = Գլոբալ ստեղների համակցությունները հասանելի չեն այս համակարգում, ուստի դրանցից ոչ մեկը չի աշխատում։
hotkey-dialog-numpad = Թվային բլոկի ստեղն

## Local Music page

local-add-folder = Ավելացնել պանակ
local-rescan = Նորից սկանավորել
local-tab-tracks = Երգեր
local-tab-albums = Ալբոմներ
local-tab-artists = Կատարողներ
local-search = Որոնել երաժշտություն
local-col-number = #
local-col-title = Վերնագիր
local-col-artist = Կատարող
local-col-album = Ալբոմ
local-col-duration = Տևողություն
local-play = Նվագարկել
local-play-next = Նվագարկել հաջորդը
local-add-to-queue = Ավելացնել հերթին
local-back = Բոլոր երգերը
local-empty-title = Երաժշտություն դեռ չկա
local-empty-body = Ավելացրեք պանակ ձեր երաժշտությամբ, և Aria-ն այն կգտնի։
local-no-tracks-title = Երգեր չեն գտնվել
local-no-tracks-body = Երգերն այստեղ կհայտնվեն, երբ Aria-ն կարդա ձեր պանակները։
local-no-results = Ձեր որոնմանը համապատասխանող երգ չկա։
# $count (Number) - how many tracks an album or an artist has
local-track-count = { $count ->
    [one] { $count } երգ
   *[other] { $count } երգ
}
# $count (Number) - how many audio files the running scan has looked at so far
library-scanning = Պանակները սկանավորվում են, դիտարկվել է { $count } ֆայլ
library-unknown-artist = Անհայտ կատարող
library-unknown-album = Անհայտ ալբոմ

## Fatal startup errors (a message box shown before Aria quits)

error-startup-title = Չհաջողվեց գործարկել Aria-ն
error-startup-window = Aria-ին չհաջողվեց բացել իր պատուհանը։
instance-unreachable-title = Aria-ն արդեն բաց է
instance-unreachable-body = Aria-ի մեկ այլ պատուհան արդեն բաց է, բայց այն չպատասխանեց։ Անցեք դրան կամ փակեք այն (առաջադրանքների կառավարչով, եթե այն չի պատասխանում) և նորից գործարկեք Aria-ն։

## Language names: endonyms, identical in every locale

lang-en = English
lang-ru = Русский
lang-hy = Հայերեն

# Home page
home-recent = Վերջերս նվագարկված
home-added = Վերջերս ավելացված
home-empty = Գրադարանը դատարկ է
home-empty-hint = Ավելացրեք երաժշտության պանակ «Կարգավորումներ», «Գրադարան» բաժնում։
home-recent-empty = Դեռ ոչինչ չի նվագարկվել։

# Liked Songs page
liked-empty = Դեռ ընտրանի չկա
liked-empty-hint = Սեղմեք սրտիկը երգի կողքին։

# Playlists page
playlists-empty = Երգացանկեր դեռ չկան
playlists-empty-hint = Ստեղծեք երգացանկ այստեղ կամ երգի ընտրացանկում ընտրեք «Ավելացնել երգացանկին»։
playlist-empty = Այս երգացանկը դատարկ է
playlist-delete = Ջնջել երգացանկը
# $name (String) - the playlist's name
playlist-delete-confirm = Ջնջե՞լ «{ $name }» երգացանկը։ Նրա երգերը կմնան ձեր գրադարանում։
playlist-remove-entry = Հեռացնել երգացանկից
# $count (Number) - how many entries of the playlist can't be shown because their files are gone or their folder was removed
playlist-unavailable = { $count ->
    [one] { $count } երգ հասանելի չէ
   *[other] { $count } երգ հասանելի չէ
}
# $count (Number) - how many tracks a playlist has
playlist-track-count = { $count ->
    [one] { $count } երգ
   *[other] { $count } երգ
}

## Output path, exclusive mode and quality
output-bit-perfect = Առանց փոփոխության
output-bit-perfect-hint = Aria-ն երգի նմուշները սարքին է փոխանցում անփոփոխ։ Մեկնարկը, դադարը, շարունակումը և առաջ-հետ անցումը մարում են 5 մվ-ում․ երգերի անընդմեջ միացումներում մարում չկա։
output-resampled = Վերաչափված
output-resampled-hint = Բացառիկ ելք՝ այնպիսի հաճախականությամբ, որը երգը չունի, ուստի նմուշները վերահաշվվում են։
output-converted = Փոխակերպված
output-converted-hint = Բացառիկ ելք, բայց նմուշները ֆայլինը չեն․ կորուստներով կամ լողացող ստորակետով աղբյուր, անհայտ, 24 բիթից ավելի կամ նվազեցված բիթայնություն, փոխված ալիքներ կամ անջատված ձայն։
output-mixed = Խառնված ձայնի հետ
output-mixed-hint = Ձայնային վահանակի ձայնը խառնված է հոսքին, ուստի այն ճշգրիտ չէ։
output-system-mixer = Համակարգի խառնիչ
output-system-mixer-hint = Նվագարկում համակարգի խառնիչով, որը կարող է փոխել նմուշները։
player-volume-locked = Ձայնը կարգավորվում է սարքում, քանի դեռ բացառիկ ռեժիմը միացված է։
player-mic-on = Խոսափողը միացված է․ ձեր ձայնը գնում է երկրորդ սարքին։ Սեղմեք՝ անջատելու համար։
player-mic-failed = Չհաջողվեց բացել խոսափողը։ Սեղմեք՝ այն անջատելու համար։
player-mic-device = Խոսափող՝ { $name }
settings-exclusive = Բացառիկ ռեժիմ
settings-exclusive-hint = Մինչ Aria-ն նվագում է, մյուս ծրագրերը լռում են այս սարքում։ Մակարդակը կարգավորեք սարքում։
settings-exclusive-windows-only = Բացառիկ ռեժիմը հասանելի է միայն Windows-ում։
quality-lossless = Առանց կորստի
quality-hi-res = Hi-Res
local-col-quality = Որակ
local-lossless-only = Միայն առանց կորստի

## Soundboard page and settings

nav-soundboard = Ձայնային վահանակ
soundboard-empty = Ձայներ դեռ չկան
soundboard-empty-hint = Ավելացրեք կարճ աուդիոֆայլեր՝ դրանք մեկ սեղմումով կամ ստեղների համակցությամբ նվագարկելու համար։
soundboard-add = Ավելացնել ձայներ…
soundboard-stop-all = Կանգնեցնել բոլորը
sound-rename = Վերանվանել
sound-hotkey = Ստեղների համակցություն…
sound-hotkey-none = Չկա
sound-volume = Ձայնի ուժգնություն
sound-remove = Հեռացնել
# $name (String) - the sound's name
sound-remove-confirm = Հեռացնե՞լ «{ $name }» ձայնը ձայնային վահանակից։ Ֆայլը չի ջնջվում։
settings-soundboard = Ձայնային վահանակ
settings-sound-device = Երկրորդ սարք
settings-sound-device-none = Չկա
settings-sound-target = Նվագարկել ձայները
settings-sound-target-mine = Իմ սարքում
settings-sound-target-second = Երկրորդ սարքում
settings-sound-target-both = Երկու սարքերում
settings-sound-target-note = Երկրորդ սարք ընտրված չէ, ուստի ձայները նվագարկվում են ձեր սարքում։
settings-global-hotkeys = Գլոբալ ստեղների համակցություններ
settings-global-hotkeys-hint = Համակցությունները աշխատում են, երբ ուշադրությունը մեկ այլ ծրագրի վրա է։ Aria-ն ստանում է միայն ձեր սահմանած համակցությունները։
settings-stop-hotkey = «Կանգնեցնել բոլորը» համակցություն
settings-voice-chat-hint = Aria-ն վիրտուալ մալուխ չի տեղադրում և երբեք ձայնը ուղղակիորեն իրական խոսափողի մեջ չի նվագարկում։ Եթե մալուխն ընտրված է որպես երկրորդ սարք և զրույցի խոսափող, զրույցը լսում է ձայները, ընդհանուր երաժշտությունը և ձեր խոսափողը։
settings-share-music = Երաժշտությունը նաև երկրորդ սարքին
settings-share-music-hint = Զրույցի ընկերները լսում են այն, ինչ դուք նվագարկում եք։ Ձեր ձայնի մակարդակն ու անջատումը դրա վրա չեն ազդում։
settings-share-music-volume = Երաժշտության ձայնը զրույցում
settings-mic-device = Խոսափող
settings-mic-is-cable = Սա վիրտուալ մալուխ է, ոչ թե խոսափող․ այն մալուխ ուղարկելիս զրույցը կլսի ինքն իրեն, ուստի Aria-ն այն չի բացի։ Ընտրեք իրական խոսափողը։
settings-mic-default = Համակարգի լռելյայն
settings-mic-send = Ուղարկել իմ խոսափողը երկրորդ սարքին
settings-mic-send-hint = Խոսափողը բաց է միայն, քանի դեռ սա միացված է և երկրորդ սարքն ընտրված է։ Նրա ձայնը գնում է միայն այնտեղ․ Aria-ն այն չի ձայնագրում և չի պահում։
settings-mic-volume = Խոսափողի ձայնը
settings-mic-hotkey = Խոսափողը միացնելու և անջատելու համակցություն
settings-chat-needs-device = Ընտրեք երկրորդ սարք՝ երաժշտությունը կամ խոսափողը զրույց ուղարկելու համար։
settings-chat-same-device = Երկրորդ սարքը նույնն է, որով նվագում է երաժշտությունը, ուստի զրույցին ոչինչ չի հասնի։ Ընտրեք վիրտուալ մալուխ։
# $name (String) - the name of the virtual cable found
settings-cable-found = Գտնվեց վիրտուալ մալուխ՝ { $name }
settings-cable-use = Ընտրել
settings-cable-guide-1 = Ձայնը զրույց ուղարկելու համար տեղադրեք անվճար վիրտուալ մալուխ, օրինակ՝ VB-CABLE․
settings-cable-guide-link = VB-CABLE, պաշտոնական էջ
settings-cable-guide-2 = Այնուհետև վերագործարկեք Aria-ն կամ նորից բացեք կարգավորումները։
settings-cable-guide-3 = Ընտրեք մալուխն այստեղ որպես երկրորդ սարք։ Զրույցի ծրագրում որպես խոսափող ընտրեք դրա ձայնագրման կողմը (VB-CABLE-ի դեպքում՝ «CABLE Output»)։
settings-cable-hint-vb = Զրույցի ծրագրում որպես խոսափող ընտրեք «CABLE Output»։
settings-cable-hint-other = Զրույցի ծրագրում որպես խոսափող ընտրեք այս մալուխի ձայնագրման սարքը։

## Spotify notices
spotify-session-ended = Spotify-ի նիստն ավարտվել է։ Կրկին միացեք Կարգավորումներում։
spotify-port-busy = Aria-ն չի կարող ընդունել մուտքը. այս համակարգչի 43819 պորտը զբաղված է։
spotify-sign-in-denied = Spotify մուտքը չեղարկվեց։
spotify-sign-in-timed-out = Spotify մուտքը չափազանց երկար տևեց։ Փորձեք կրկին։
spotify-browser-failed = Aria-ն չկարողացավ բացել դիտարկիչը Spotify մուտքի համար։
spotify-offline = Aria-ն չի կարողանում կապվել Spotify-ի հետ։ Ստուգեք կապը։
# $seconds (Number) - how long Spotify asked Aria to wait
spotify-rate-limited = Spotify-ը խնդրեց Aria-ին սպասել { $seconds } վ՝ նախքան կրկին դիմելը։
spotify-rate-limited-long = Spotify-ը խնդրեց Aria-ին սպասել մոտ { $hours } ժ { $minutes } ր։ Մինչ այդ Aria-ն Spotify-ին ոչինչ չի ուղարկում, իսկ դրանից հետո միացումը կրկին կաշխատի։
spotify-premium-required = Spotify սարքերում նվագարկելու համար անհրաժեշտ է Spotify Premium։
spotify-no-device = Spotify-ի ակտիվ սարք չկա։ Նախ բացեք Spotify-ը որևէ սարքում։
spotify-not-allow-listed = Այս Spotify հաշիվը դեռ Aria-ի թույլատրված ցանկում չէ։ Խնդրեք հավելվածի սեփականատիրոջը ավելացնել այն Spotify-ի մշակողի վահանակում։
# $message (String) - Spotify's own error message, in English
spotify-error = Spotify-ի պատասխանը. { $message }
spotify-keyring-failed = Aria-ն չկարողացավ պահպանել Spotify մուտքը. հաջորդ անգամ պետք է կրկին միանաք։
spotify-signed-in-page = Դուք միացված եք Aria-ին։ Կարող եք փակել այս ներդիրը։

## Settings: Spotify
settings-spotify = Spotify
settings-spotify-connect = Միացնել Spotify-ը
settings-spotify-waiting = Սպասում ենք դիտարկիչին…
settings-spotify-cancel = Չեղարկել
# $name (String) - the Spotify account's display name
settings-spotify-connected = Միացված է որպես { $name }
settings-spotify-device = Նվագարկել
settings-spotify-active-device = Ակտիվ սարքը
settings-spotify-refresh = Թարմացնել գրադարանը
settings-spotify-disconnect = Անջատել
settings-spotify-disconnect-confirm = Անջատե՞լ Spotify-ը։ Aria-ն կմոռանա մուտքը և ձեր Spotify գրադարանը։
settings-spotify-allow-list = Քանի դեռ Aria-ի Spotify հավելվածը մշակման ռեժիմում է, կարող են միանալ միայն այն հաշիվները, որոնք ավելացրել է սեփականատերը (մինչև 5)։
settings-spotify-no-keyring = Այս համակարգում բանալիների պահոց չկա, ուստի պետք է միանաք Aria-ի յուրաքանչյուր գործարկման ժամանակ։
settings-spotify-premium = Ձեր սարքերում նվագարկելու համար անհրաժեշտ է Spotify Premium։

## Player bar: Spotify
# $device (String) - the name of the Spotify device playing
player-spotify-on = { $device } սարքում
player-spotify-not-here = Հասանելի չէ Spotify նվագարկման համար
player-devices-connect = Միացրեք Spotify-ը Կարգավորումներում՝ սարք ընտրելու համար

## Spotify pages
spotify-page-signed-out = Միացրեք Spotify-ը՝ ձեր երաժշտությունն այստեղ տեսնելու համար։
spotify-loading = Spotify գրադարանը բեռնվում է…
spotify-search-hint = Որոնել Spotify-ում
spotify-search-none = Spotify-ում համապատասխան ոչինչ չգտնվեց։
spotify-songs = Երգեր
spotify-albums = Ալբոմներ
spotify-artists = Կատարողներ
spotify-playlists = Երգացանկեր
# $count (Number) - how many saved tracks there are
spotify-liked = Հավանած երգեր ({ $count })
spotify-empty = Այստեղ դեռ ոչինչ չկա։
# $owner (String) - the playlist owner's name
spotify-by = հեղինակ՝ { $owner }

## Spotify: review fixes
spotify-load-failed = Aria-ն չկարողացավ բեռնել սա Spotify-ից։ Փորձեք «Թարմացնել գրադարանը» Կարգավորումներում։
spotify-sign-in-failed-page = Aria-ն չմիացավ Spotify-ին։ Վերադարձեք Aria և փորձեք կրկին։

## Full-screen record
player-full-screen = Ամբողջ էկրանով
player-exit-full-screen = Դուրս գալ ամբողջ էկրանից
vinyl-finish = Ձայնապնակի տեսքը
vinyl-finish-random = Պատահական
vinyl-finish-black = Սև
vinyl-finish-tinted = Գունավոր
vinyl-finish-splatter = Ցայտերով
vinyl-speed = Արագություն
vinyl-rpm = { $rpm } պտ/ր
player-mini-player = Մինի նվագարկիչ
mini-title = Aria մինի նվագարկիչ
mini-back = Վերադառնալ Aria
mini-on-top = Միշտ վերևում
mini-close = Փակել մինի նվագարկիչը
vinyl-finish-marble = Մարմարե
vinyl-finish-custom = Ձեր վինիլը
vinyl-new = Նոր վինիլ…
vinyl-new-name = Իմ վինիլ { $number }
vinyl-name = Անուն
vinyl-delete = Ջնջել այս վինիլը
vinyl-style = Ոճ
vinyl-style-solid = Միագույն
vinyl-style-splatter = Ցայտերով
vinyl-style-marble = Մարմարե
vinyl-style-picture = Նկար
vinyl-colour = Գույն
vinyl-colour-main = Հիմնական գույն
vinyl-colour-second = Երկրորդ գույն
vinyl-colour-third = Երրորդ գույն
vinyl-picture = Նկար
vinyl-picture-choose = Ընտրել նկար…
vinyl-picture-none = Նկարը դեռ ընտրված չէ. մինչ այդ ձայնապնակը սև է։
vinyl-preview = Նախադիտում
settings-spotify-play-in-aria = Նվագարկել Aria-ում
settings-spotify-play-in-aria-hint = Spotify-ը նվագում է Edge-ի կամ Chrome-ի փոքր պատուհանում, որը Aria-ն ինքն է բացում և փակում։ Կարող եք այն ծալել։ Անհրաժեշտ է Spotify Premium։
settings-spotify-reconnect = Նորից միացնել
settings-spotify-reconnect-hint = Մեկ անգամ նորից միացրեք, որպեսզի Spotify-ը թույլ տա Aria-ին ինքը նվագարկել երաժշտություն։
spotify-device-aria = Aria (այս համակարգիչը)
spotify-player-starting = Aria-ի Spotify նվագարկիչը գործարկվում է…
spotify-player-reconnect = Նորից միացրեք Spotify-ը Կարգավորումներում, որպեսզի այն նվագի Aria-ում։
spotify-player-premium = Aria-ում Spotify նվագարկելու համար անհրաժեշտ է Spotify Premium։
spotify-player-no-drm = Այս դիտարկիչը չի կարող նվագարկել Spotify (չունի պատճենապաշտպանության մասը)։ Տեղադրեք Chrome կամ Edge։
spotify-player-failed = Spotify-ը չկարողացավ սա նվագարկել Aria-ում։
spotify-player-timeout = Aria-ի Spotify նվագարկիչը չգործարկվեց։
spotify-player-launch-failed = Aria-ն չկարողացավ բացել նվագարկչի պատուհանը։
spotify-player-closed = Spotify նվագարկչի պատուհանը փակվեց․ սեղմեք նվագարկել՝ այն նորից բացելու համար։
spotify-player-tab = Edge կամ Chrome չգտնվեց, ուստի Spotify-ը նվագում է ձեր դիտարկիչի ներդիրում։ Սեղմեք այնտեղ «Սկսել»։
spotify-player-autoplay = Սեղմեք «Սկսել» Aria-ի Spotify էջում, որպեսզի այն նվագի։
player-page-title = Aria — Spotify
player-page-playing = Aria-ն նվագում է Spotify այս պատուհանում։ Կարող եք այն ծալել․ փակելը կդադարեցնի Spotify-ը Aria-ում։
player-page-starting = Գործարկվում է…
player-page-ready = Պատրաստ է
player-page-failed = Spotify-ը չկարողացավ այստեղ գործարկվել։ Aria-ն կասի պատճառը։
player-page-start = Սկսել
player-page-reload = Փակեք այս պատուհանը և սեղմեք նվագարկել Aria-ում։

## Spotify: likes and playlists
spotify-like = Ավելացնել հավանած երգերին
spotify-unlike = Հեռացնել հավանած երգերից
spotify-remove-from-playlist = Հեռացնել այս երգացանկից
spotify-remove-every-copy = Spotify-ը երգացանկից հեռացնում է այս երգի բոլոր օրինակները։
spotify-reconnect-to-edit = Վերամիացեք Կարգավորումներ → Spotify բաժնում՝ երգեր հավանելու և երգացանկեր փոխելու համար։
spotify-added = Ավելացվեց «{ $playlist }» երգացանկին
spotify-created = Ստեղծվեց «{ $playlist }» երգացանկը
spotify-follow-only = Spotify-ը ցույց չի տալիս այն երգացանկերի բովանդակությունը, որոնց միայն հետևում եք։ Սեղմեք՝ նվագարկելու համար։
spotify-playlist-back = Հետ
spotify-playlist-play = Նվագարկել
spotify-playlist-empty = Այս երգացանկը դատարկ է։
spotify-playlist-failed = Aria-ն չկարողացավ բեռնել այս երգացանկը Spotify-ից։
spotify-playlist-loading = Երգացանկը բեռնվում է…
settings-spotify-reconnect-edit-hint = Վերամիացեք մեկ անգամ, որպեսզի Spotify-ը թույլ տա Aria-ին հավանել երգեր և փոխել ձեր երգացանկերը։
