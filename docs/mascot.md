# Mimi · maskot Lunette 0.5

Di bilah mengambang, Mimi tetap mengintip saat panel ringkas. Ia bisa tidur dan menari tanpa kursor di atas bilah. Arahkan kursor ke bilah selama 90 ms untuk membuka panel. Setelah kursor keluar selama 220 ms, panel mulai menutup. Masuk lagi untuk membatalkan penutupan. Klik Mimi untuk membuatnya memantul. Klik lagu atau panah untuk membuka panel. Keduanya memiliki tombol terpisah agar kontrol musik tetap bisa digunakan.

## Preferensi

- **Mengintip tanpa hover** aktif secara bawaan. Matikan untuk kembali ke tampilan khusus hover. Tinggi bilah tetap sesuai pengaturan. Mimi di bawah memakai ruang tambahan di luar bilah. Di kiri dan kanan, ukuran Mimi dibatasi setinggi bilah saat ringkas. Applet Cinnamon memakai ikon sendiri.

- Di **Maskot**, pilih Kanan (bawaan, mengintip tegak dari tepi luar mengikuti lengkungan bilah di samping panah), Bawah (mengintip terbalik dari tengah bawah panel) atau Kiri (tegak di dalam bilah), ukuran 24–96 px, kecepatan 25–200%, waktu tidur 5–1800 detik dan ekspresi Otomatis, Lembut, Ceria atau Mengantuk. Ekspresi manual mengunci wajah. Setiap reaksi memiliki sakelar sendiri.
- Pilih **Gambar lokal** untuk menggunakan PNG atau JPEG hingga 5 MiB. File tetap di lokasi aslinya. Jika tidak terbaca, Lunette kembali ke Mimi. Gambar lokal tetap tegak dan utuh. Gambar tunggal ikut bergerak sebagai satu bagian tanpa animasi wajah atau telinga terpisah.
- Matikan animasi atau pilih durasi 0 untuk pose statis. Durasi standar buka/tutup, hover dan transisi pudar masing-masing 350, 175 dan 225 ms. Kecepatan Mimi diatur terpisah.
- Tanpa dukungan SVG GdkPixbuf, tombol maskot dapat hilang. Di Mint, periksa paket `librsvg2-common`.

## Sumber gambar dan rig

Edit [mimi.svg](../assets/mimi.svg) pada kanvas transparan 192 × 192. Pertahankan baris pembuka SVG, grup datar bernama dan blok defs di akhir untuk pembaca lapisan Rust. Impor salinan ke editor Rive jika ingin membuat rig sendiri. Aplikasi belum memuat file .riv.

| Grup | Titik putar (x, y) | Gerak |
| --- | --- | --- |
| left-ear / right-ear | 75,66 / 117,66 | Rotasi berlawanan |
| body, feet, paw-left, cheeks, nose | 96,158 | Miring bersama tubuh |
| paw-right | 123,132 | Melambai |
| eyes | 96,92 | Kedip dan lengkung ekspresi |

Peregangan tubuh berpusat di 96,177. Tepi area gambar memotong badan Mimi. Kedua kaki depan digambar terpisah agar tetap menempel di tepi saat kepala bergerak. Implementasi baru dapat mengganti trait `Renderer` di `src/mascot/rig.rs`. GTK menyimpan lapisan pada dua kali ukuran tombol dan menghentikan timer saat widget dilepas dari layar.

## Perilaku untuk rig

`src/mascot/motion.rs` menentukan pose tujuan. Prioritas dari atas ke bawah. Saat input berubah, interpolasi berlanjut dari pose terakhir.

1. Klik memulai ulang lompatan 580 ms. Tugas dan Pomodoro yang selesai dapat memicu lambaian singkat saat Mimi terlihat. Aktifkan pita di Preferensi bila diinginkan.
2. Hover membuka telinga dan posisi horizontal kursor memiringkan badan.
3. Saat pertama terlihat, Mimi melambai selama 1,45 detik.
4. Setelah 15 detik tanpa interaksi dengan Mimi, Mimi memejamkan mata dan menurunkan telinga jika musik berhenti. Napas pelan saat tidur mengikuti sakelar napas dan berhenti di Power Saver. Lunette tidak melacak input desktop.
5. Pengisian daya memberi senyum. Baterai ≤20% tanpa pengisian membuat mata mengantuk. Status diperiksa setiap 30 detik saat terlihat.
6. Status Playing dari pemutar memicu gerak berirama termasuk saat mengisi daya. Tanpa spektrum, Mimi hanya mengayun pelan. Saat spektrum aktif, lonjakan bass memicu pantulan dan ayunan bergantian, dengan jarak minimal 180 ms untuk menahan pemicu ganda. Bass yang konstan tidak memicu pantulan berulang. Ini perkiraan ketukan dari spektrum keluaran yang sudah terlihat. Lunette tidak membuka aliran audio tambahan. Pause menghentikan gerak musik.
7. Saat santai, Mimi bernapas dan berkedip dalam siklus bawaan 5 detik.
