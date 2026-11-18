# Reconly Privacy Notice / Notis Privasi Reconly

| Field | Value |
| --- | --- |
| Version / Versi | 1.3 |
| Effective date / Tarikh berkuat kuasa | 18 November 2026 |
| Status | Portfolio demo / Demo portfolio |
| Languages | English and Bahasa Malaysia |
| Review status | Not legal advice; professional review required / Bukan nasihat guaman; semakan profesional diperlukan |

Reconly is an independent portfolio and demonstration project. It is not a registered company,
incorporated entity or commercial SaaS service. This notice is not legal advice and has not been
approved by a lawyer. No registered business address or legal representative is claimed.

Reconly ialah projek portfolio dan demonstrasi bebas. Ia bukan syarikat berdaftar, entiti
diperbadankan atau perkhidmatan SaaS komersial. Notis ini bukan nasihat guaman dan belum disemak
oleh peguam. Tiada alamat perniagaan berdaftar atau wakil sah didakwa.

## English

### Portfolio demo restriction

**Do not upload real financial records, confidential business information, personal data, bank
account details, payment card data or information you are not authorised to disclose.** Use only
the synthetic sample data in `sample-data/` or other fictional records.

The demo uses Clerk for sign-in, sessions and organization identity. Business data is scoped to the
active organization and limited to signed-in organization members. Do not treat an upload as
private or confidential.

### Information collected

- **Website and server logs:** IP address, date/time, requested URL including query parameters,
  HTTP status, referrer and user-agent may be recorded by Nginx or the hosting platform. Nginx
  access logging is enabled in the supplied Docker image. The API is configured to log operational
  events at info level and is not designed to log CSV payloads, supplier names, amounts or
  references.
- **Demo uploads:** original filename, file hash, column mapping, imported
  invoice/payment fields (invoice number, supplier name, dates, amount, currency,
  purchase order and payment/invoice references), reconciliation
  settings/results, exception notes (including the Clerk author ID) and status
  history. CSV data and PDF-extracted text are processed in memory; the raw CSV
  or PDF is not retained as a separate file by the application. PDF extraction
  uses self-hosted Poppler and Tesseract and may retain temporary files only
  during processing.
- **Browser storage:** `reconly.theme`, `reconly.language` and up to five
  `reconly.recent-searches:<user>:<organization>` entries in localStorage. Recent searches are
  stored separately for each signed-in user and organization and may contain supplier names or
  other text you type. These values remain in the browser and are not sent to the API except when
  you submit a search.
- **Google Fonts:** the app requests Inter and IBM Plex Mono from Google. Google receives your IP
  address and browser request headers. Reconly does not control Google's processing.
- **Account and organization data:** Clerk processes your email address, name, profile image,
  sign-in/session data, organization membership and invitations. Reconly stores a local user record
  linked to your Clerk user ID, your organization role, exception note author IDs and audit events.
  The app does not include analytics scripts, advertising pixels or cross-site tracking.

### Why information is used

To operate, maintain and protect the demo; import, validate and process CSV and reviewed PDF files; run matching,
display findings and generate exports; preserve demo history and exception workflow; remember
browser preferences; respond to enquiries; and comply with applicable legal obligations.

### Legal basis under the PDPA

Where the Malaysian Personal Data Protection Act 2010 applies, processing may rely on consent when
you choose to use the demo or submit an enquiry, legitimate interests in operating and protecting a
portfolio demo, and legal obligations where applicable. No contractual necessity is claimed for
uploaded data. Do not upload data without a lawful basis.

### Storage, retention and deletion

Uploaded data is stored in PostgreSQL, either in a local Docker Compose volume or in the deployment's
database service, scoped to an organization. Accounts and memberships are managed through Clerk and
the Reconly organization APIs. There is no self-service account-deletion workflow; contact the
maintainer to request deletion. Data may remain until the operator removes it or deletes the
database. Server and hosting logs follow the relevant hosting/container configuration, which this
repository does not set or verify. Browser localStorage remains until cleared; recent searches can
be cleared in the search menu, on sign-out or on organization switch.

### Sharing and third parties

The current demo uses a Vercel frontend in region sin1 (Singapore), a Render API in Singapore
(Southeast Asia), and a Neon PostgreSQL database in Asia Pacific (Singapore). Clerk provides
authentication and organization membership. Vercel, Render, Neon and Clerk process data as service
providers. Google Fonts is used for font delivery. GitHub hosts the source repository and processes
information when you use its issue tracker. Reconly does not sell personal data or share it for
advertising.

### Cross-border processing

The current demo processes application data in Singapore, outside Malaysia. Vercel's global CDN,
Clerk and Google Fonts may process data in other locations. This cross-border processing occurs when
you use the demo. Do not upload real personal data to this demo.

### Security

Reconly uses Clerk authentication and organization-scoped role checks, a 10 MB upload limit, a
10,000-row CSV limit, server-side CSV validation, parameterised SQL, export formula neutralisation,
non-root containers and web security headers. There is no application-level rate limiting, malware
scanning or encryption-at-rest guarantee. CORS is not access control. See the Security and Data
Handling document for actual controls and known gaps.

### Your choices and rights

You can avoid uploading data, clear localStorage and use fictional search terms. If you accidentally
submit personal data, contact the maintainer immediately through the repository issue tracker
without repeating the data, and request deletion. Uploads are associated with an organization and an
account, so the maintainer may be able to identify the relevant data. Subject to applicable law, PDPA
rights may include access, correction, withdrawal of consent and deletion; requests are handled on a
best-efforts basis for this demo.

### Children, changes and language

The demo is not directed to children. This notice may be updated; the version and effective date will
change. English and Bahasa Malaysia versions are provided and are intended to describe the same
practices. If there is an inconsistency, contact the maintainer before relying on the notice.

### Contact

For privacy enquiries, open a non-sensitive issue in the [Reconly GitHub issue
tracker](https://github.com/akashkko/reconly/issues) and ask for a private channel. Do not include
personal data, financial records or confidential information in a public issue. For security reports,
follow [SECURITY.md](https://github.com/akashkko/reconly/blob/main/SECURITY.md) and do not open a
public issue for a suspected vulnerability.

## Bahasa Malaysia

### Sekatan demo portfolio

**Jangan muat naik rekod kewangan sebenar, maklumat perniagaan sulit, data peribadi, butiran akaun
bank, data kad pembayaran atau maklumat yang anda tidak dibenarkan dedahkan.** Gunakan hanya data
sintetik dalam `sample-data/` atau rekod rekaan lain.

Demo menggunakan Clerk untuk daftar masuk, sesi dan identiti organisasi. Data perniagaan diasingkan
mengikut organisasi aktif dan terhad kepada ahli organisasi yang telah daftar masuk. Jangan anggap
sebarang muat naik sebagai peribadi atau sulit.

### Maklumat yang dikumpul

- **Log laman web dan pelayan:** alamat IP, tarikh/masa, URL yang diminta termasuk parameter
  pertanyaan, status HTTP, perujuk dan user-agent mungkin direkod oleh Nginx atau platform
  pengehosan. Log akses Nginx diaktifkan dalam imej Docker yang disediakan. API merekod peristiwa
  operasi pada tahap info dan tidak direka untuk merekod muatan CSV, nama pembekal, jumlah atau
  rujukan.
- **Muat naik demo:** nama fail asal, hash fail, pemetaan lajur, medan
  invois/pembayaran yang diimport (nombor invois, nama pembekal, tarikh, jumlah,
  mata wang, pesanan belian dan rujukan pembayaran/invois), tetapan/hasil
  rekonsiliasi, nota pengecualian (termasuk ID pengarang Clerk) dan sejarah
  status. Data CSV dan teks yang diekstrak daripada PDF diproses dalam memori;
  fail CSV atau PDF mentah tidak disimpan sebagai fail berasingan. Pengekstrakan
  PDF menggunakan Poppler dan Tesseract yang dihoskan sendiri dan mungkin
  menyimpan fail sementara hanya semasa pemprosesan.
- **Storan pelayar:** `reconly.theme`, `reconly.language` dan sehingga lima
  `reconly.recent-searches:<user>:<organization>` dalam localStorage. Carian terkini disimpan
  secara berasingan bagi setiap pengguna dan organisasi yang daftar masuk, dan boleh mengandungi
  nama pembekal atau teks yang anda taip. Nilai ini kekal dalam pelayar dan tidak dihantar kepada
  API kecuali apabila anda menyerahkan carian.
- **Google Fonts:** aplikasi meminta Inter dan IBM Plex Mono daripada Google. Google menerima alamat
  IP dan pengepala permintaan pelayar anda. Reconly tidak mengawal pemprosesan Google.
- **Data akaun dan organisasi:** Clerk memproses alamat e-mel, nama, imej profil, data
  daftar masuk/sesi, keahlian organisasi dan jemputan anda. Reconly menyimpan rekod pengguna
  setempat yang dikaitkan dengan ID pengguna Clerk, peranan organisasi, ID pengarang nota
  pengecualian dan peristiwa audit. Aplikasi tidak mengandungi skrip analitik, piksel pengiklanan
  atau penjejakan merentas laman.

### Tujuan, asas undang-undang dan penyimpanan

Maklumat digunakan untuk mengendalikan, menyelenggara dan melindungi demo; mengimport, mengesahkan
dan memproses CSV; menjalankan padanan, memaparkan penemuan dan menghasilkan eksport; mengekalkan
sejarah demo dan aliran kerja pengecualian; mengingati pilihan pelayar; menjawab pertanyaan; dan
mematuhi kewajipan undang-undang.

Setakat PDPA terpakai, pemprosesan mungkin bergantung pada persetujuan, kepentingan sah dalam
mengendalikan dan melindungi demo portfolio, dan kewajipan undang-undang. Tiada keperluan kontrak
didakwa untuk data yang dimuat naik. Jangan muat naik data tanpa asas sah.

Data disimpan dalam PostgreSQL, sama ada dalam volum Docker Compose setempat atau perkhidmatan
pangkalan data deployment, dan diasingkan mengikut organisasi. Akaun dan keahlian diurus melalui
Clerk dan API organisasi Reconly. Tiada aliran pemadaman akaun layan diri; hubungi penyelia untuk
meminta pemadaman. Data mungkin kekal sehingga pengendali memadamkannya atau memadam pangkalan
data. Log pelayan dan pengehosan mengikut konfigurasi pengehosan/kontainer yang berkenaan, yang
tidak ditetapkan atau disahkan oleh repositori ini. Storan localStorage kekal sehingga dikosongkan;
carian terkini boleh dikosongkan melalui menu carian, semasa log keluar atau semasa bertukar
organisasi.

### Perkongsian, pemindahan rentas sempadan dan keselamatan

Demo semasa menggunakan frontend Vercel di wilayah sin1 (Singapura), API Render di Singapura (Asia
Tenggara) dan pangkalan data Neon PostgreSQL di Asia Pasifik (Singapura). Clerk menyediakan
pengesahan dan keahlian organisasi. Vercel, Render, Neon dan Clerk memproses data sebagai penyedia
perkhidmatan. Google Fonts digunakan untuk penghantaran fon. GitHub mengehoskan repositori sumber dan
memproses maklumat apabila anda menggunakan penjejak isunya. Reconly tidak menjual data peribadi atau
berkongsinya untuk pengiklanan.

Demo semasa memproses data aplikasi di Singapura, di luar Malaysia. CDN global Vercel, Clerk dan
Google Fonts mungkin memproses data di lokasi lain. Pemindahan rentas sempadan ini berlaku apabila
anda menggunakan demo. Jangan muat naik data peribadi sebenar.

Reconly menggunakan pengesahan Clerk dan semakan peranan berperingkat organisasi, had muat naik
10 MB, had 10,000 baris CSV, pengesahan CSV pelayan, SQL berparameter, pengelakan formula eksport,
kontainer bukan root dan pengepala keselamatan web. Tiada had kadar, pengimbasan perisian hasad atau
jaminan penyulitan data-semasa-rehat pada peringkat aplikasi. CORS bukan kawalan akses. Lihat
dokumen Keselamatan dan Pengendalian Data.

### Pilihan, hak, kanak-kanak dan perubahan

Anda boleh mengelakkan muat naik, mengosongkan localStorage dan menggunakan istilah carian rekaan.
Jika anda secara tidak sengaja menyerahkan data peribadi, hubungi penyelia segera melalui penjejak
isu repositori tanpa mengulangi data tersebut, dan minta pemadaman. Muat naik dikaitkan dengan
organisasi dan akaun, jadi penyelia mungkin dapat mengenal pasti data berkenaan. Tertakluk kepada
undang-undang, hak PDPA mungkin termasuk akses, pembetulan, penarikan persetujuan dan pemadaman;
permintaan diuruskan secara usaha terbaik untuk demo ini.

Demo tidak ditujukan kepada kanak-kanak. Notis ini boleh dikemas kini; versi dan tarikh berkuat
kuasa akan berubah. Versi bahasa Inggeris dan Bahasa Malaysia bertujuan menerangkan amalan yang
sama. Jika terdapat percanggahan, hubungi penyelia sebelum bergantung pada notis ini.

### Hubungi

Untuk pertanyaan privasi, buka isu tidak sensitif di [penjejak isu GitHub
Reconly](https://github.com/akashkko/reconly/issues) dan minta saluran peribadi. Jangan masukkan
data peribadi, rekod kewangan atau maklumat sulit dalam isu awam. Untuk laporan keselamatan, ikuti
[SECURITY.md](https://github.com/akashkko/reconly/blob/main/SECURITY.md) dan jangan buka isu awam
untuk kerentanan yang disyaki.
