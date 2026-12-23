<div align="center">

# Lunette

**Ultimate Dynamic Island on Linux**

Panel kecil untuk musik, agenda, pengingat, dan sesi fokus di Linux Mint.

![Lunette ringkas dengan sampul album, judul lagu, dan spektrum mini](docs/images/compact.png)

![Panel Lunette dengan sampul album dan spektrum audio bergerak](docs/images/music.gif)

[Instalasi](#instalasi) · [Musik](#musik) · [Galeri](#galeri) · [Kustomisasi](docs/customization.md) · [MIT](LICENSE)

</div>

Mimi mengintip saat bilah mengambang masih ringkas. Arahkan kursor ke bilah untuk membuka panel. Geser keluar untuk menutupnya. Klik lagu atau panah di ujung kanan untuk membuka panel. Panah tetap terlihat saat musik diputar. Jam muncul saat panel terbuka jika widget jam aktif. Klik lagi untuk menciutkan. Tombol roda gigi membuka **Preferensi**, dan tombol daya menutup aplikasi. Saat musik diputar, kamu bisa melihat lagu yang sedang berjalan tanpa berpindah jendela.

Lunette v0.5 ditulis dalam Rust dengan GTK 3. Target yang sudah diuji adalah **Linux Mint 22.3, Cinnamon, X11, x86_64**. Wayland dan desktop lain belum diuji. Tidak ada akun Lunette, telemetri, atau server web lokal.

> GIF dan [gambar statis](docs/images/expanded.png) diambil dari aplikasi dengan pemutar simulasi, sampul orisinal, serta sinyal audio uji. Persentase CPU dan RAM di panel menunjukkan penggunaan seluruh komputer.

Bilah ringkas memakai tinggi bawaan 30 px. Sembilan batang spektrum menonjolkan bass di kiri dan rentang vokal di tengah hingga kanan. Instrumen pada frekuensi yang sama ikut terlihat. Ukuran bawaan Mimi 46 px saat panel terbuka dan maksimal setinggi bilah saat mengintip dari samping dalam mode ringkas. Mimi bergoyang bergantian ke kiri dan kanan mengikuti lonjakan bass saat spektrum aktif. Pengaturan tersimpan tetap berlaku.

## Perubahan dalam pengujian

Cabang kerja ini masih memakai nomor 0.5.0. Gambar di atas berasal dari versi sebelumnya. Lihat [catatan perubahan](CHANGELOG.md) dan [hasil pengujian](docs/development.md).

- Pilih pemutar di kartu musik. Otomatis mengutamakan pemutar aktif. Pilihan manual disimpan dengan nama D-Bus. Bila pemutarnya hilang, Lunette memakai pemutar lain yang tersedia. Posisi, durasi, geser lagu, volume, acak, dan ulang mengikuti kemampuan yang dilaporkan pemutar.
- Di **Tugas**, gunakan tombol edit untuk mengganti nama, menandai penting, mengubah jadwal, atau menunda 5, 10, 15, atau 30 menit. Masukkan waktu lokal seperti `2027-01-15 09:00`, `14:30` atau `+10`. Interval ulang 0 berarti sekali. Tombol urungkan memulihkan penghapusan terakhir selama aplikasi berjalan.
- Di **Catatan**, pilih nomor catatan, tekan + untuk menambah, atau cari teks di catatan aktif. Urungkan dan ulangi berlaku sampai pindah catatan. Jika penyimpanan terakhir gagal saat keluar, periksa ruang disk dan izin folder, lalu pilih **Coba lagi**. Memilih **Keluar tanpa menyimpan** membuang perubahan yang masih tertunda.
- **Fokus** mendukung jeda panjang setiap empat Pomodoro saat kelanjutan otomatis aktif. Arahkan kursor ke statistik untuk melihat riwayat. Durasi tidak menghitung waktu laptop ditangguhkan di Linux. Jika pemulihan sesi aktif, Lunette menyimpan progres saat mulai, jeda, keluar, dan tiap menit saat berjalan. Sesi dibuka dalam keadaan dijeda. Jika aplikasi terhenti mendadak, progres sejak penyimpanan terakhir bisa hilang.
- Di **Preferensi**, coba preset warna di pratinjau, mode sistem atau jadwal, profil kinerja, dan reaksi Mimi. Mode Jangan Ganggu menahan pemberitahuan. Notifikasi kesalahan simpan tetap tampil. Pemantauan volume, senyap, dan headphone bersifat opsional dan memakai `pactl`. Pilihan English masih sebagian dan berlaku setelah aplikasi dibuka ulang.

### Data dan pemulihan

Tutup Lunette dan salin direktori `$XDG_CONFIG_HOME/lunette/` (bawaan `~/.config/lunette/`) sebelum mencoba build ini. File planner lama dibaca langsung. Saat disimpan, format baru tetap memuat `note` dan `tasks`. Versi lama dapat membuang data tambahan saat menyimpan. Pulihkan salinan lama sebelum menurunkan versi.

Jika planner tidak bisa dibaca, editor terkunci. Tutup aplikasi, simpan salinan direktori, lalu jalankan `./target/release/lunette --restore-planner`. Perintah memeriksa `planner.bak` dan menyimpan file lama sebagai `planner.before-*` sebelum pemulihan. Cadangan ada di perangkat yang sama. Jangan bagikan atau masukkan file tersebut ke Git.

## Kenalan dengan Mimi

![Mimi mengintip dari sisi kanan island di samping panah](docs/images/mimi-idle.png)

Mimi tetap terlihat, tidur, atau joget saat kursor jauh dari bilah. Matikan **Preferensi → Maskot → Mengintip tanpa hover** jika ingin Mimi hanya muncul saat kursor masuk. Posisi bawaan **Kanan** membuat Mimi mengintip tegak di samping panah, dengan telinga mengarah ke atas dan sebagian badan tersembunyi di balik bilah. Pilihan Kiri dan Bawah tetap tersedia. Klik Mimi agar ia memantul. Arahkan kursor ke Mimi untuk menggerakkan telinganya. Saat musik diputar, Mimi ikut bergoyang. Wajahnya berubah ketika baterai lemah atau sedang diisi. Setelah 15 detik tanpa interaksi dengan Mimi, ia tidur jika musik berhenti. Gerakkan kursor di atasnya untuk membangunkannya.

Di **Preferensi → Maskot**, atur ukuran, sisi, ekspresi, kecepatan dan reaksi satu per satu. Kamu juga bisa memakai PNG atau JPEG sendiri. Baca [panduan maskot](docs/mascot.md) atau edit [vektor Mimi](assets/mimi.svg).

![Tema terang dengan Mimi di sebelah kanan dan panel tugas](docs/images/light.png)

## Instalasi

### 1. Siapkan alat build

Pasang paket untuk mengompilasi Lunette. Paket tambahan pada baris terakhir mengaktifkan spektrum audio, unduhan sampul, dan notifikasi desktop.

```bash
sudo apt update
sudo apt install git build-essential pkg-config libgtk-3-dev librsvg2-common
sudo apt install pulseaudio-utils curl libnotify-bin
```

Pasang **Rust stable** dengan [rustup](https://rustup.rs/) sebagai pengguna biasa. Buka terminal baru dan cek bahwa perintah berikut tersedia.

```bash
rustc --version
cargo --version
```

### 2. Unduh dan jalankan

```bash
git clone https://github.com/KenyaLim/lunette.git
cd lunette
cargo build --release --locked
./run.sh
```

Kalau sudah punya folder proyek, langsung masuk ke folder itu dan jalankan dua perintah terakhir. Build pertama perlu internet untuk mengambil dependensi. Setelah itu, `./run.sh` memakai binary yang sudah ada. Jangan jalankan Lunette dengan sudo.

### 3. Pasang ke menu aplikasi (sekali saja)

Setelah build, jalankan dari folder proyek tanpa sudo:

```bash
sh install.sh
```

Buka menu aplikasi Cinnamon, cari **Lunette**, lalu klik ikonnya. Untuk akses
satu klik, klik kanan Lunette di menu dan pilih **Add to panel / Tambahkan ke
panel**. Setelah itu tidak perlu terminal atau `run.sh` lagi.

Installer menyalin binary dan ikon Mimi ke `$XDG_DATA_HOME/lunette/` (default
`~/.local/share/lunette/`) dan launcher ke `applications/lunette.desktop` di
direktori data yang sama. Folder proyek boleh dipindahkan; pengaturan dan
catatan tetap di direktori konfigurasi semula. Tidak mengubah panel atau
autostart secara otomatis. Installer memakai shell dan utilitas standar Linux;
aplikasi tetap binary Rust/GTK, tanpa Python untuk instalasi atau launcher.
Untuk memperbarui versi terpasang, build ulang lalu jalankan installer lagi.
Tutup dan buka kembali Lunette untuk memakai versi baru.

### 4. Buka otomatis setelah login

Di Cinnamon, buka **Startup Applications → + → Choose application**, lalu
pilih **Lunette** yang sudah dipasang melalui langkah sebelumnya.

Pilih jeda sekitar tiga detik jika tersedia. Cukup buat satu entri.

Alternatifnya, setelah menutup aplikasi, jalankan `~/.local/share/lunette/lunette --autostart on` atau `--autostart off`. Gunakan jalur instalasi yang sebenarnya jika variabel XDG diubah.

Untuk pintasan global, tambahkan perintah khusus lewat pengaturan Keyboard Cinnamon. Pakai jalur absolut binary dengan argumen `--island`, `--play-pause`, atau `--preferences`. Lunette harus sudah berjalan. Aplikasi tidak menetapkan kombinasi tombol.

### 5. Seret atau pasang di panel Cinnamon

**Mode mengambang** — Cari **enam titik biru di kiri bilah**. Saat kursor berubah menjadi tangan, tahan tombol kiri, seret, lalu lepas. Judul lagu atau jam juga bisa diseret. Lunette menyimpan monitor dan posisi di `config.json`. Klik ikon rumah di bagian bawah dashboard untuk kembali ke tengah atas monitor utama, 8 px dari tepi area kerja. Pengaturan lain tetap tersimpan.

**Mode panel** — Setelah build, jalankan `./install-applet.sh` tanpa sudo. Tutup versi lama lewat tombol daya sebelum menjalankan versi baru.

1. Klik kanan panel Cinnamon → **Applets → Kelola**. Cari **Lunette** lalu tekan **+**.
2. Klik ikon Mimi atau judul lagu untuk membuka dashboard. Jika Lunette belum berjalan, klik akan menjalankan binary dari folder proyek. Panel vertikal menyembunyikan teks judul.
3. Klik kanan Lunette → **Mode edit panel · seret applet**. Seret applet lalu matikan mode edit lewat klik kanan panel Cinnamon.
4. Lepas Lunette dari panel untuk kembali ke bilah mengambang. Reset lewat menu klik kanan applet saat Lunette berjalan mengatur lokasi mengambang berikutnya. Cinnamon yang mengatur urutan applet.

Applet dipasang di `~/.local/share/cinnamon/applets/lunette@kenyalim/` atau direktori data XDG. Jika folder proyek pindah atau kode applet berubah, lepas applet, jalankan kembali installer dan tambahkan lagi. Mode panel menampilkan Mimi, judul lagu dan tujuh batang spektrum pink–biru. Untuk melihat sampul dan kontrol lengkap, klik applet. Jika grafik belum muncul, aktifkan **Preferensi → Alat → Spektrum audio** dan **Spektrum saat ringkas**. Pastikan lagu diputar dan `parec` tersedia.

### Pembaruan

Tutup Lunette lewat tombol daya dan simpan perubahan kode lokal sebelum memperbarui.

```bash
git pull --ff-only
cargo build --release --locked
./run.sh
```

Untuk berhenti memakai Lunette, nonaktifkan entri Startup Applications dan tutup panel lewat tombol daya. Data pribadi tetap tersimpan di folder konfigurasi.

## Musik

Buka **Preferensi → Widget → Musik**, lalu putar lagu di pemutar yang mendukung MPRIS. Lunette menerima perubahan judul dan status lewat D-Bus. Tidak perlu `playerctl`. Kalau ada beberapa pemutar, Lunette mengutamakan pemutar yang sedang memainkan lagu.

| Pengaturan di Preferensi → Alat | Fungsi |
| --- | --- |
| Sampul album | Menampilkan gambar kecil di panel ringkas dan sampul lebih besar di tab Utama. |
| Sampul daring (HTTPS) | Mengizinkan unduhan dari layanan gambar yang didukung. Matikan untuk memakai gambar lokal saja. |
| Spektrum audio | Menampilkan 32 pita frekuensi yang mengikuti suara keluaran komputer. |
| Spektrum saat ringkas | Menampilkan sembilan pita pada bilah mengambang atau tujuh di applet Cinnamon. Matikan agar pemantauan audio berhenti saat panel ditutup. |

**Sampul** berasal dari metadata `mpris:artUrl`. Lunette mendukung PNG dan JPEG hingga 5 MiB, dari file lokal atau host HTTPS terpilih seperti `i.scdn.co` dan `i.ytimg.com`. Gambar diproses di memori. Jika gambar tidak tersedia, Lunette menampilkan ikon piringan. Mengaktifkan sampul daring membuat permintaan langsung ke penyedia gambar.

**Spektrum** membaca monitor keluaran default melalui `parec` ketika musik diputar dan visualisasi terlihat. Suara dari aplikasi lain yang memakai keluaran yang sama juga bisa memengaruhi grafik. Lunette tidak memilih mikrofon, menyimpan rekaman, atau mengunggah audio. Saat musik dijeda atau visualisasi tidak terlihat, proses pemantauan dihentikan.

### Kalau musik tidak muncul

| Gejala | Yang perlu dicek |
| --- | --- |
| Judul kosong | Jalankan `busctl --user list \| grep org.mpris.MediaPlayer2` saat lagu diputar. Pastikan pemutar menyediakan kontrol media desktop. |
| Hanya terlihat ikon piringan | Pastikan `curl` tersedia dan sampul daring aktif. Beberapa pemutar tidak mengirim gambar atau memakai format dan host lain. |
| Grafik datar | Cek `command -v parec` dan `pactl list short sources`. Pastikan ada monitor keluaran dan suara sedang diputar. Setelah mengganti perangkat audio, jeda lalu putar lagi. |
| Panel ringkas hanya menampilkan panah | Aktifkan **Widget → Lagu saat ringkas** dan pastikan lagu tidak dijeda. |

## Galeri

| Tugas & pengingat | Fokus |
| --- | --- |
| ![Pengingat dengan jam dan pilihan pengulangan](docs/images/tasks.png) | ![Pomodoro dijeda dengan kontrol lanjut dan atur ulang](docs/images/focus.png) |
| Masukkan judul, lalu `14:30` untuk jam lokal berikutnya atau `+10` untuk 10 menit lagi. Kosongkan waktu untuk tugas biasa. | Pilih Pomodoro 25 menit, istirahat 5 menit, timer, atau stopwatch. Mulai tiap sesi secara manual. Waktu berjalan terlihat di panel ringkas. |
| **Catatan** | **Waktu** |
| ![Catatan lokal dengan simpan otomatis](docs/images/notes.png) | ![Progres hari dan jam di empat kota](docs/images/world.png) |
| Tulis catatan pendek. Lunette menyimpannya otomatis setelah kamu berhenti mengetik. | Lihat progres hari lokal dan waktu Jakarta, Tokyo, London, serta New York. |

![Pengingat muncul di panel ringkas](docs/images/alert.png)

Warna petunjuk nama tugas dan waktu mengikuti tema. Saat mengetik, bingkai kolom memakai warna aksen.

Untuk pengingat rutin, pilih **Minum**, **Jeda mata**, atau **Peregangan**, lalu klik **Tambah**. Centang tugas untuk menghentikan pengingat. Menyembunyikan tab Tugas tetap membiarkan jadwal aktif.

Lunette perlu berjalan agar pengingat muncul. Setelah laptop bangun atau aplikasi dibuka kembali, jadwal yang terlewat digabung dalam satu pemberitahuan. Banner tampil selama sepuluh detik. Judul tugas juga bisa masuk riwayat notifikasi Cinnamon. Matikan **Preferensi → Alat → Notifikasi desktop** jika ingin banner saja. Timer dan stopwatch direset saat aplikasi keluar.

## Google Calendar

Integrasi ini opsional. Pasang komponen berikut jika belum tersedia di Mint.

```bash
sudo apt install gnome-online-accounts-gtk evolution-data-server python3-gi gir1.2-ecal-2.0 gir1.2-edataserver-1.2 gir1.2-ical-3.0
```

1. Aktifkan **Preferensi → Widget → Google Calendar**.
2. Klik **Google Calendar ↗** di tab Utama. Tambahkan akun Google di Akun Daring Mint dan aktifkan akses kalender.
3. Tunggu sinkronisasi, lalu klik ikon muat ulang. Pilih tanggal untuk melihat acara dalam tujuh hari ke depan.

Lunette membaca kalender Google yang aktif di Evolution Data Server lewat helper Python singkat. Mint mengelola autentikasi dan sinkronisasi. Lunette tidak menyimpan kredensial atau acara di file konfigurasinya. Untuk memutus akun, gunakan Akun Daring Mint.

## Transparansi

![Pengaturan opasitas dan pratinjau Lunette](docs/images/transparency.png)

Buka **Preferensi → Transparansi**. Matikan sakelar untuk membuat bilah mengambang dan dashboard solid. Aktifkan lagi untuk memakai nilai sebelumnya. Geser **Opasitas latar** untuk mengatur latar saja, atau **Seluruh jendela** untuk ikut meredupkan teks, ikon dan Mimi. Nilai lebih kecil berarti lebih transparan.

Preset **Tipis** (35%), **Sedang** (65%) dan **Pekat** (90%) menjaga opasitas seluruh jendela di 100%. Pratinjau menggunakan warna tema yang tersimpan. Klik **Simpan** untuk menerapkan atau **Batal** untuk membatalkan. Efek transparansi memerlukan compositor. Latar panel Cinnamon tetap mengikuti pengaturan Cinnamon.

## Tampilan dan data lokal

- **Widget** mengatur isi panel utama, posisi, format jam, dan opsi selalu di atas. **Alat** mengatur musik, tab tambahan, dan notifikasi.
- **Ukuran & posisi** mengatur monitor, jarak dari tepi, ukuran dan animasi. Panel melebar sambil membuka dan isinya muncul bertahap. Setel **Animasi** ke `0` untuk mematikan transisi.
- **Tema** menyediakan preset Gelap dan Terang, pilihan font dan ketebalan (Regular hingga Bold), serta pengaturan latar, teks, aksen, dan warna sekunder. Dua warna terakhir membentuk gradasi spektrum.
  Default baru memakai Ubuntu Sans Bold dengan jam dan judul lebih tebal. Pilihan font yang sudah tersimpan tetap berlaku.
- Setelah menyimpan Preferensi, pengaturan ada di `$XDG_CONFIG_HOME/lunette/` atau `~/.config/lunette/`. File `config.json` berisi pengaturan, `custom.css` berisi gaya opsional, dan `planner.json` berisi tugas serta catatan dalam teks biasa. Jangan unggah folder ini ke GitHub.

Lihat [contoh konfigurasi dan GTK CSS](docs/customization.md) untuk pengaturan manual dan urutan widget. Untuk tes, arsitektur, serta batasan platform, baca [panduan pengembangan](docs/development.md).

## Lisensi

[MIT](LICENSE). Binding Rust GTK 3 yang dipakai saat ini sudah ditandai tidak dipelihara oleh pengembangnya. Dukungan jangka panjang perlu dievaluasi sebelum distribusi yang lebih luas.
