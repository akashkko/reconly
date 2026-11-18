import type { LegalSection } from '@/components/legal/LegalArticle';
import { LegalContact } from './LegalContact';

export function privacySections(language: 'en' | 'ms'): LegalSection[] {
  if (language === 'ms') {
    return [
      {
        id: 'tentang-notis',
        title: 'Tentang notis ini',
        content: (
          <>
            <p>
              Reconly ialah projek portfolio dan demonstrasi bebas. Ia bukan syarikat berdaftar,
              entiti diperbadankan atau perkhidmatan SaaS komersial. Notis ini menerangkan bagaimana
              laman web dan aplikasi demo Reconly mengendalikan maklumat.
            </p>
            <p>
              Notis ini disediakan untuk demo portfolio. Ia bukan nasihat guaman dan belum disemak
              oleh peguam. Tiada alamat perniagaan berdaftar atau wakil sah didakwa.
            </p>
            <p>
              Penyelia projek Reconly bertanggungjawab terhadap demo ini setakat data peribadi
              diproses. Jika anda tidak bersetuju dengan notis ini, jangan gunakan demo atau muat
              naik apa-apa data.
            </p>
          </>
        ),
      },
      {
        id: 'sekatan-demo',
        title: 'Sekatan demo portfolio',
        content: (
          <>
            <p>
              <strong>
                Jangan muat naik rekod kewangan sebenar, maklumat perniagaan sulit, data peribadi,
                butiran akaun bank, data kad pembayaran atau apa-apa maklumat yang anda tidak
                dibenarkan untuk dedahkan.
              </strong>{' '}
              Gunakan hanya data sintetik yang disediakan dalam repositori atau rekod rekaan lain.
            </p>
            <p>
              Demo menggunakan Clerk untuk daftar masuk, sesi dan identiti organisasi. Data
              perniagaan diasingkan mengikut organisasi aktif, dan akses terhad kepada ahli
              organisasi yang telah daftar masuk. Jangan anggap sebarang muat naik sebagai peribadi
              atau sulit.
            </p>
          </>
        ),
      },
      {
        id: 'maklumat-dikumpul',
        title: 'Maklumat yang dikumpul',
        content: (
          <>
            <h3>Log laman web dan pelayan</h3>
            <p>
              Pelayan web dan platform pengehosan mungkin merekod alamat IP, tarikh dan masa, URL
              yang diminta termasuk parameter pertanyaan, status HTTP, perujuk dan user-agent. Log
              akses Nginx diaktifkan dalam imej Docker yang disediakan. API dikonfigurasikan untuk
              merekod peristiwa operasi pada tahap info dan tidak direka untuk merekod muatan CSV,
              nama pembekal, jumlah atau rujukan.
            </p>
            <h3>Muat naik demo</h3>
            <p>
              Jika anda memuat naik CSV atau PDF, Reconly menyimpan data yang
              diperlukan untuk menjalankan demo: nama fail asal, hash fail,
              pemetaan lajur, medan invois dan pembayaran yang diimport (seperti
              nombor invois, nama pembekal, tarikh, jumlah, mata wang, pesanan
              belian dan rujukan pembayaran/invois), tetapan dan hasil
              rekonsiliasi, serta nota (termasuk ID pengarang Clerk) dan sejarah
              status pengecualian. Data CSV dan teks PDF diproses dalam memori;
              fail CSV atau PDF mentah tidak disimpan sebagai fail berasingan
              oleh aplikasi. Pengekstrakan PDF menggunakan Poppler dan
              Tesseract yang dihoskan sendiri dan fail sementara dipadam selepas
              semakan atau pengesahan.
            </p>
            <h3>Storan pelayar</h3>
            <p>
              Reconly menggunakan localStorage untuk tema, bahasa dan sehingga lima carian terkini.
              Carian terkini disimpan secara berasingan bagi setiap pengguna dan organisasi yang
              daftar masuk, dan boleh dikosongkan apabila anda log keluar atau bertukar organisasi.
              Carian terkini boleh mengandungi nama pembekal atau teks lain yang anda masukkan.
              Nilai ini kekal dalam pelayar anda dan tidak dihantar kepada pelayan kecuali apabila
              anda menyerahkan carian.
            </p>
            <h3>Fon pihak ketiga</h3>
            <p>
              Aplikasi web meminta Google Fonts (Inter dan IBM Plex Mono) daripada Google. Google
              menerima alamat IP dan pengepala permintaan pelayar anda sebagai sebahagian daripada
              permintaan itu. Reconly tidak mengawal pemprosesan oleh Google.
            </p>
            <h3>Pengesahan dan data organisasi</h3>
            <p>
              Clerk menyediakan pengesahan, kuki sesi dan data keahlian organisasi. Clerk menerima
              butiran akaun seperti alamat e-mel, nama dan imej profil anda, bersama maklumat sesi
              dan organisasi. Reconly menyimpan rekod pengguna setempat dan peranan keahlian
              organisasi untuk mengawal akses kepada data kewangan. Demo tidak mengandungi skrip
              analitik, piksel pengiklanan atau penjejakan merentas laman.
            </p>
          </>
        ),
      },
      {
        id: 'tujuan',
        title: 'Mengapa maklumat digunakan',
        content: (
          <ul>
            <li>Mengendalikan, menyelenggara dan melindungi demo portfolio.</li>
            <li>Mengimport, mengesahkan dan memproses fail CSV yang anda pilih untuk dimuat naik.</li>
            <li>Menjalankan padanan, memaparkan penemuan dan menghasilkan eksport laporan.</li>
            <li>Mengekalkan sejarah demo, tetapan dan aliran kerja pengecualian.</li>
            <li>Mengingati pilihan tema, bahasa dan carian terkini dalam pelayar anda.</li>
            <li>Menjawab pertanyaan privasi atau keselamatan yang anda hantar.</li>
            <li>Mematuhi kewajipan undang-undang yang terpakai.</li>
          </ul>
        ),
      },
      {
        id: 'asas-undang',
        title: 'Asas pemprosesan di bawah PDPA',
        content: (
          <>
            <p>
              Setakat Akta Perlindungan Data Peribadi 2010 Malaysia (PDPA) terpakai, pemprosesan
              mungkin bergantung pada persetujuan anda apabila anda memilih untuk menggunakan demo
              atau menghantar pertanyaan; kepentingan sah dalam mengendalikan dan melindungi demo
              portfolio; dan kewajipan undang-undang yang terpakai.
            </p>
            <p>
              Oleh kerana demo ini bukan perkhidmatan komersial, keperluan kontrak tidak didakwa
              untuk data yang dimuat naik. Jangan muat naik data yang anda tidak mempunyai asas
              sah untuk berikan.
            </p>
          </>
        ),
      },
      {
        id: 'penyimpanan',
        title: 'Penyimpanan, tempoh dan pemadaman',
        content: (
          <>
            <p>
              Data yang dimuat naik disimpan dalam PostgreSQL, sama ada dalam volum Docker Compose
              setempat atau perkhidmatan pangkalan data yang digunakan oleh deployment, dan
              diasingkan mengikut organisasi. Akaun dan keahlian diurus melalui Clerk dan API
              organisasi Reconly. Tiada aliran pemadaman akaun layan diri; hubungi penyelia untuk
              meminta pemadaman. Data mungkin kekal sehingga pengendali memadamkannya atau memadam
              pangkalan data. Log pelayan dan pengehosan dikekalkan mengikut konfigurasi
              pengehosan/kontainer yang berkenaan, yang tidak ditetapkan atau disahkan oleh
              repositori ini.
            </p>
            <p>
              Storan localStorage kekal sehingga anda mengosongkannya dalam pelayar. Carian terkini
              boleh dikosongkan melalui menu carian, semasa log keluar atau semasa bertukar
              organisasi.
            </p>
          </>
        ),
      },
      {
        id: 'perkongsian',
        title: 'Perkongsian dan pihak ketiga',
        content: (
          <>
            <p>
              Demo semasa menggunakan Vercel di wilayah sin1 (Singapura) untuk frontend, Render di
              Singapura (Asia Tenggara) untuk API, dan Neon PostgreSQL di Asia Pasifik (Singapura)
              untuk pangkalan data. Clerk menyediakan pengesahan dan identiti organisasi, dan boleh
              memproses data akaun, sesi dan organisasi di wilayah yang disokong oleh
              perkhidmatannya. Vercel, Render, Neon dan Clerk memproses data sebagai penyedia
              pengehosan atau identiti.
            </p>
            <p>
              Google Fonts digunakan untuk penghantaran fon. GitHub mengehoskan repositori sumber
              dan mungkin memproses maklumat apabila anda menggunakan penjejak isunya. Reconly
              tidak menjual data peribadi atau berkongsinya untuk pengiklanan.
            </p>
          </>
        ),
      },
      {
        id: 'rentas-sempadan',
        title: 'Pemprosesan rentas sempadan',
        content: (
          <>
            <p>
              Demo semasa memproses data aplikasi di Singapura, di luar Malaysia. CDN global Vercel,
              Clerk dan Google Fonts mungkin memproses data di lokasi lain. Pemindahan rentas
              sempadan ini berlaku apabila anda menggunakan demo. Jangan muat naik data peribadi
              sebenar.
            </p>
            <p>
              <strong>Jangan muat naik data peribadi sebenar ke demo ini.</strong>
            </p>
          </>
        ),
      },
      {
        id: 'keselamatan',
        title: 'Keselamatan',
        content: (
          <>
            <p>
              Reconly menggunakan Clerk untuk pengesahan dan identiti organisasi, had muat naik 10
              MB, had 10,000 baris CSV, pengesahan CSV, pertanyaan SQL berparameter, pengelakan
              formula eksport, kontainer bukan root dan pengepala keselamatan web. Peranan
              organisasi mengehadkan tindakan pentadbiran dan kewangan. Butiran lanjut terdapat
              dalam halaman Keselamatan &
              Pengendalian Data.
            </p>
            <p>
              Tiada had kadar di peringkat aplikasi, pengimbasan perisian hasad atau jaminan
              penyulitan data-semasa-rehat pada peringkat aplikasi. Demo ini disediakan untuk data
              sintetik sahaja.
            </p>
          </>
        ),
      },
      {
        id: 'hak-anda',
        title: 'Pilihan dan hak anda',
        content: (
          <>
            <p>
              Anda boleh mengelakkan muat naik data, mengosongkan localStorage dan menggunakan istilah
              carian rekaan. Jika anda secara tidak sengaja menyerahkan data peribadi, hubungi
              penyelia dengan segera melalui penjejak isu repositori tanpa mengulangi data tersebut,
              dan minta pemadaman.
            </p>
            <p>
              Oleh kerana muat naik dikaitkan dengan organisasi dan akaun, penyelia mungkin dapat
              mengenal pasti data berkenaan. Tertakluk kepada undang-undang yang terpakai, hak PDPA
              mungkin termasuk akses, pembetulan, penarikan persetujuan dan pemadaman; permintaan
              akan diuruskan secara usaha terbaik untuk demo ini.
            </p>
          </>
        ),
      },
      {
        id: 'kanak-kanak',
        title: 'Kanak-kanak',
        content: (
          <p>
            Demo ini tidak ditujukan kepada kanak-kanak dan tidak bertujuan untuk digunakan oleh
            kanak-kanak. Jangan hantar data peribadi kanak-kanak.
          </p>
        ),
      },
      {
        id: 'perubahan',
        title: 'Perubahan kepada notis ini',
        content: (
          <p>
            Kami boleh mengemas kini notis ini dari semasa ke semasa. Versi dan tarikh berkuat kuasa
            di atas akan berubah. Anda harus menyemak notis baharu sebelum terus menggunakan demo.
          </p>
        ),
      },
      {
        id: 'hubungi',
        title: 'Hubungi',
        content: <LegalContact language="ms" />,
      },
      {
        id: 'bahasa',
        title: 'Bahasa',
        content: (
          <p>
            Versi bahasa Inggeris dan Bahasa Malaysia disediakan. Kedua-duanya bertujuan menerangkan
            amalan yang sama. Jika terdapat percanggahan, hubungi penyelia sebelum bergantung pada
            notis ini.
          </p>
        ),
      },
    ];
  }

  return [
    {
      id: 'about-this-notice',
      title: 'About this notice',
      content: (
        <>
          <p>
            Reconly is an independent portfolio and demonstration project. It is not a registered
            company, incorporated entity or commercial SaaS offering. This notice explains how the
            Reconly website and demo application handle information.
          </p>
          <p>
            This notice is provided for the portfolio demo. It is not legal advice and has not been
            approved by a lawyer. No registered business address or legal representative is
            claimed.
          </p>
          <p>
            The maintainer of the Reconly project is responsible for the demo to the extent personal
            data is processed. If you do not agree with this notice, do not use the demo or upload
            any data.
          </p>
        </>
      ),
    },
    {
      id: 'portfolio-restriction',
      title: 'Portfolio demo restriction',
      content: (
        <>
          <p>
            <strong>
              Do not upload real financial records, confidential business information, personal
              data, bank account details, payment card data or any information you are not
              authorised to disclose.
            </strong>{' '}
            Use only the synthetic sample data supplied with the repository or other fictional
            records.
          </p>
          <p>
            The demo uses Clerk for sign-in, sessions and organization identity. Business data is
            scoped to the active organization, and access is limited to signed-in organization
            members. Do not treat any upload as private or confidential.
          </p>
        </>
      ),
    },
    {
      id: 'information-collected',
      title: 'Information collected',
      content: (
        <>
          <h3>Website and server logs</h3>
          <p>
            The web server and hosting platform may record IP address, date and time, requested URL
            including query parameters, HTTP status, referrer and user-agent. Nginx access logging
            is enabled in the supplied Docker image. The API is configured to log operational events
            at info level and is not designed to log CSV payloads, supplier names, amounts or
            references.
          </p>
          <h3>Demo uploads</h3>
          <p>
            If you upload a CSV or PDF, Reconly stores the data needed to run the demo: original
            filename, file hash, column mapping, imported invoice and payment fields (such as
            invoice number, supplier name, dates, amount, currency, purchase order and
            payment/invoice references), reconciliation settings and results, and exception notes
            (including the Clerk author ID) and status history. CSV data and PDF text are processed
            in memory; the raw CSV or PDF file is not retained as a separate file by the
            application. PDF extraction uses self-hosted Poppler and Tesseract, and temporary
            files are deleted after preview or confirmation.
          </p>
          <h3>Browser storage</h3>
          <p>
            Reconly uses localStorage for theme, language and up to five recent searches. Recent
            searches are stored separately for each signed-in user and organization and can be
            cleared when you sign out or switch organization. They can contain supplier names or
            other text you enter. These values stay in your browser and are not sent to the server
            except when you submit a search.
          </p>
          <h3>Third-party fonts</h3>
          <p>
            The web app requests Google Fonts (Inter and IBM Plex Mono) from Google. Google receives
            your IP address and browser request headers as part of that request. Reconly does not
            control Google&apos;s processing.
          </p>
          <h3>Authentication and organization data</h3>
          <p>
            Clerk provides authentication, session cookies and organization membership data. Clerk
            receives account details such as your email address, name and profile image, together
            with session and organization information. Reconly stores a local user record and
            organization membership role so it can apply access control to financial data. The demo
            does not include analytics scripts, advertising pixels or cross-site tracking.
          </p>
        </>
      ),
    },
    {
      id: 'why-used',
      title: 'Why information is used',
      content: (
        <ul>
          <li>To operate, maintain and protect the portfolio demo.</li>
          <li>To import, validate and process the CSV or PDF files you choose to upload.</li>
          <li>To run matching, display findings and generate report exports.</li>
          <li>To preserve demo history, settings and the exception workflow.</li>
          <li>To remember theme, language and recent search preferences in your browser.</li>
          <li>To respond to privacy or security enquiries you send.</li>
          <li>To comply with applicable legal obligations.</li>
        </ul>
      ),
    },
    {
      id: 'legal-basis',
      title: 'Legal basis under the PDPA',
      content: (
        <>
          <p>
            Where the Malaysian Personal Data Protection Act 2010 (PDPA) applies, processing may rely
            on your consent when you choose to use the demo or submit an enquiry; legitimate
            interests in operating and protecting a portfolio demo; and legal obligations where
            applicable.
          </p>
          <p>
            Because the demo is not a commercial service, no contractual necessity is claimed for
            uploaded data. Do not upload data you do not have a lawful basis to provide.
          </p>
        </>
      ),
    },
    {
      id: 'storage-retention',
      title: 'Storage, retention and deletion',
      content: (
        <>
          <p>
            Uploaded data is stored in PostgreSQL, either in a local Docker Compose volume or in the
            database service used by the deployment, scoped to an organization. Accounts and
            memberships are managed through Clerk and the Reconly organization APIs. There is no
            self-service account-deletion workflow; contact the maintainer to request deletion. Data
            may remain until the operator removes it or deletes the database. Server and hosting logs
            are retained according to the relevant hosting/container configuration, which this
            repository does not set or verify.
          </p>
          <p>
            Browser localStorage remains until you clear it in your browser. Recent searches can be
            cleared through the search menu, on sign-out or on organization switch.
          </p>
        </>
      ),
    },
    {
      id: 'sharing',
      title: 'Sharing and third parties',
      content: (
        <>
          <p>
            The current demo uses a Vercel frontend in region sin1 (Singapore), a Render API in
            Singapore (Southeast Asia), and a Neon PostgreSQL database in Asia Pacific (Singapore).
            Clerk provides authentication and organization identity, and may process account,
            session and organization data in the regions supported by its service. Vercel, Render,
            Neon and Clerk process data as hosting or identity providers.
          </p>
          <p>
            Google Fonts is used for font delivery. GitHub hosts the source repository and may
            process information when you use its issue tracker. Reconly does not sell personal data
            or share it for advertising.
          </p>
        </>
      ),
    },
    {
      id: 'cross-border',
      title: 'Cross-border processing',
      content: (
        <>
          <p>
            The current demo processes application data in Singapore, outside Malaysia. Vercel's
            global CDN, Clerk and Google Fonts may process data in other locations. This
            cross-border processing occurs when you use the demo. Do not upload real personal data.
          </p>
          <p>
            <strong>Do not upload real personal data to this demo.</strong>
          </p>
        </>
      ),
    },
    {
      id: 'security',
      title: 'Security',
      content: (
        <>
          <p>
            Reconly uses Clerk for authentication and organization identity, a 10 MB upload limit, a
            10,000-row CSV limit, CSV validation, parameterised SQL queries, export formula
            neutralisation, non-root containers and web security headers. Organization roles limit
            administrative and financial actions. More detail is in the Security &amp; Data Handling
            page.
          </p>
          <p>
            There is no application-level rate limiting, malware scanning or application-level
            encryption-at-rest guarantee. The demo is provided for synthetic data only.
          </p>
        </>
      ),
    },
    {
      id: 'your-rights',
      title: 'Your choices and rights',
      content: (
        <>
          <p>
            You can avoid uploading data, clear localStorage and use fictional search terms. If you
            accidentally submit personal data, contact the maintainer immediately through the
            repository issue tracker without repeating the data, and request deletion.
          </p>
          <p>
            Because uploads are associated with an organization and an account, the maintainer may
            be able to identify the relevant data. Subject to applicable law, PDPA rights may include
            access, correction, withdrawal of consent and deletion; requests are handled on a
            best-efforts basis for this demo.
          </p>
        </>
      ),
    },
    {
      id: 'children',
      title: 'Children',
      content: (
        <p>
          The demo is not directed to children and is not intended for use by children. Do not
          submit children&apos;s personal data.
        </p>
      ),
    },
    {
      id: 'changes',
      title: 'Changes to this notice',
      content: (
        <p>
          We may update this notice from time to time. The version and effective date above will
          change. You should review the new notice before continuing to use the demo.
        </p>
      ),
    },
    {
      id: 'contact',
      title: 'Contact',
      content: <LegalContact />,
    },
    {
      id: 'language',
      title: 'Language',
      content: (
        <p>
          English and Bahasa Malaysia versions are provided. They are intended to describe the same
          practices. If there is an inconsistency, contact the maintainer before relying on the
          notice.
        </p>
      ),
    },
  ];
}
