//! Modo demonstração (MOSAIC_MAIL_DEMO=1): uma conta, pastas e mensagens
//! inventadas, sem rede e sem gravar nada. Usado nas capturas de tela.

use crate::account::{Account, DEFAULT_SIGNATURE};
use crate::address::Address;
use crate::cache::CachedFolder;
use crate::contacts::Suggestion;
use crate::discovery::discover;
use crate::folders::{Folder, build_folder};
use crate::message::{Attachment, Message, build_preview};

pub const ADDRESS: &str = "lucas@exemplo.com.br";
const MINUTE: i64 = 60;
const HOUR: i64 = 3600;
const DAY: i64 = 86_400;

pub fn account() -> Account {
    let servers = discover("a@gmail.com").unwrap_or_default();
    Account {
        id: ADDRESS.to_string(),
        name: ADDRESS.to_string(),
        address: ADDRESS.to_string(),
        display_name: "Lucas Almeida".to_string(),
        username: ADDRESS.to_string(),
        imap: servers.imap,
        smtp: servers.smtp,
        signature: DEFAULT_SIGNATURE.to_string(),
    }
}

pub fn folders() -> Vec<Folder> {
    let list: [(&str, &[&str], u32); 8] = [
        ("INBOX", &[], 4),
        ("Rascunhos", &["\\Drafts"], 0),
        ("Enviados", &["\\Sent"], 0),
        ("Arquivo", &["\\Archive"], 0),
        ("Spam", &["\\Junk"], 2),
        ("Lixeira", &["\\Trash"], 0),
        ("Faturas", &[], 1),
        ("Viagens", &[], 0),
    ];
    list.iter()
        .map(|(name, attributes, unread)| {
            let attributes: Vec<String> = attributes.iter().map(|a| a.to_string()).collect();
            Folder { unread: *unread, ..build_folder(name, Some("/"), &attributes) }
        })
        .collect()
}

pub fn suggestions() -> Vec<Suggestion> {
    [
        ("Ana Ribeiro", "ana.ribeiro@exemplo.com.br"),
        ("Ágata Souza", "agata@exemplo.com.br"),
        ("Bruno Lima", "bruno.lima@exemplo.com.br"),
        ("Carla Mendes", "carla@empresa.com.br"),
        ("Diego Martins", "diego.martins@exemplo.com.br"),
        ("Helena Costa", "helena@exemplo.com.br"),
    ]
    .iter()
    .map(|(name, address)| Suggestion { name: name.to_string(), address: address.to_string() })
    .collect()
}

/// Uma mensagem de demonstração `ago` segundos atrás.
struct Sample {
    from: (&'static str, &'static str),
    subject: &'static str,
    body: &'static str,
    ago: i64,
    seen: bool,
    flagged: bool,
    urgent: bool,
    attachments: &'static [(&'static str, usize)],
}

const SAMPLE: Sample = Sample {
    from: ("", ""),
    subject: "",
    body: "",
    ago: 0,
    seen: true,
    flagged: false,
    urgent: false,
    attachments: &[],
};

fn me() -> Address {
    Address::new("Lucas Almeida", ADDRESS)
}

fn build_message(uid: u32, sample: &Sample, now: i64) -> Message {
    let attachments = sample
        .attachments
        .iter()
        .map(|(name, size)| Attachment { name: name.to_string(), size: *size, mime: String::new() })
        .collect();
    Message {
        uid,
        message_id: format!("demo-{uid}@exemplo.com.br"),
        from: Address::new(sample.from.0, sample.from.1),
        to: vec![me()],
        subject: sample.subject.to_string(),
        date: now - sample.ago,
        preview: build_preview(sample.body),
        body: sample.body.to_string(),
        attachments,
        seen: sample.seen,
        flagged: sample.flagged,
        urgent: sample.urgent,
        ..Message::default()
    }
}

fn inbox_samples() -> Vec<Sample> {
    vec![
        Sample {
            from: ("Ana Ribeiro", "ana.ribeiro@exemplo.com.br"),
            subject: "Reunião de planejamento",
            body: "Oi, pessoal!\n\nConfirmando a reunião de amanhã às 10h na sala 3. Tragam as ideias para o próximo trimestre.\n\nAté lá,\nAna",
            ago: 12 * MINUTE,
            seen: false,
            ..SAMPLE
        },
        Sample {
            from: ("Bruno Lima", "bruno.lima@exemplo.com.br"),
            subject: "RE: Reunião de planejamento",
            body: "Combinado, eu levo a apresentação com os números de novembro.\n\nEm qui, Ana Ribeiro escreveu:\n> Confirmando a reunião de amanhã às 10h na sala 3.",
            ago: 47 * MINUTE,
            seen: false,
            ..SAMPLE
        },
        Sample {
            from: ("Carla Mendes", "carla@empresa.com.br"),
            subject: "Prazo final: entrega do relatório",
            body: "Lucas, o relatório anual precisa ser entregue até sexta às 18h. Me avise se precisar de ajuda com os gráficos.\n\nCarla Mendes\nCoordenação",
            ago: 3 * HOUR,
            seen: false,
            flagged: true,
            urgent: true,
            ..SAMPLE
        },
        Sample {
            from: ("Loja Vitrine", "pedidos@vitrine.exemplo.com"),
            subject: "Seu pedido #48213 foi enviado",
            body: "Olá, Lucas!\n\nSeu pedido saiu para entrega e deve chegar em até 3 dias úteis. A nota fiscal está anexada.\n\nObrigado por comprar com a gente.",
            ago: DAY + 2 * HOUR,
            attachments: &[("nota-fiscal-48213.pdf", 84_211)],
            ..SAMPLE
        },
        Sample {
            from: ("Helena Costa", "helena@exemplo.com.br"),
            subject: "Fotos da viagem",
            body: "Separei as melhores fotos de Bonito. A do rio da Prata ficou incrível!\n\nBeijos,\nHelena",
            ago: 2 * DAY + 5 * HOUR,
            flagged: true,
            attachments: &[("rio-da-prata.jpg", 2_418_112), ("gruta.jpg", 1_960_334), ("por-do-sol.jpg", 2_201_870)],
            ..SAMPLE
        },
        Sample {
            from: ("Diego Martins", "diego.martins@exemplo.com.br"),
            subject: "Churrasco no sábado?",
            body: "E aí, vai ter churrasco no sábado? Posso levar o carvão e a farofa.",
            ago: 3 * DAY + HOUR,
            seen: false,
            ..SAMPLE
        },
        Sample {
            from: ("Ágata Souza", "agata@exemplo.com.br"),
            subject: "Livro que te falei",
            body: "O nome do livro é \"Vidas Secas\". Te empresto quando a gente se encontrar.",
            ago: 4 * DAY,
            ..SAMPLE
        },
        Sample {
            from: ("Condomínio Jardim", "administracao@jardim.exemplo.com"),
            subject: "Aviso: manutenção do elevador",
            body: "Prezados moradores, o elevador social ficará parado na quarta-feira, das 8h às 12h, para manutenção preventiva.",
            ago: 6 * DAY,
            urgent: true,
            ..SAMPLE
        },
        Sample {
            from: ("Ana Ribeiro", "ana.ribeiro@exemplo.com.br"),
            subject: "Receita de bolo de fubá",
            body: "Como prometido: 3 ovos, 2 xícaras de fubá, 1 de açúcar, 1 de leite, meia de óleo e 1 colher de fermento.",
            ago: 10 * DAY,
            ..SAMPLE
        },
        Sample {
            from: ("Café & Código", "boletim@cafeecodigo.exemplo.com"),
            subject: "As novidades da semana",
            body: "Nesta edição: dicas de Rust, um passeio pelo QML e a agenda de encontros de dezembro.",
            ago: 15 * DAY,
            ..SAMPLE
        },
        Sample {
            from: ("Bruno Lima", "bruno.lima@exemplo.com.br"),
            subject: "Fwd: Ingressos do show",
            body: "Segue o ingresso. Nos vemos na entrada!\n\n---------- Mensagem encaminhada ----------\nDe: Bilheteria\nAssunto: Ingressos do show",
            ago: 40 * DAY,
            attachments: &[("ingresso.pdf", 152_044)],
            ..SAMPLE
        },
    ]
}

fn sent_samples() -> Vec<Sample> {
    vec![
        Sample {
            from: ("Lucas Almeida", ADDRESS),
            subject: "RE: Fotos da viagem",
            body: "Ficaram lindas! Manda a do mirante também.",
            ago: 2 * DAY,
            ..SAMPLE
        },
        Sample {
            from: ("Lucas Almeida", ADDRESS),
            subject: "Orçamento da reforma",
            body: "Bom dia! Segue a lista de itens para o orçamento da cozinha.",
            ago: 8 * DAY,
            ..SAMPLE
        },
    ]
}

fn build_folder_cache(name: &str, samples: Vec<Sample>, now: i64) -> CachedFolder {
    let total = samples.len() as u32;
    let messages = samples.iter().enumerate().map(|(i, s)| build_message(total - i as u32, s, now)).collect();
    CachedFolder { uid_validity: 1, messages, ..CachedFolder::new(name) }
}

/// As pastas com mensagens: caixa de entrada e enviados.
pub fn caches(now: i64) -> Vec<CachedFolder> {
    vec![build_folder_cache("INBOX", inbox_samples(), now), build_folder_cache("Enviados", sent_samples(), now)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listing::{Clock, Filter, build_rows};

    #[test]
    fn every_pivot_page_has_messages() {
        let inbox = &caches(1_796_396_400)[0];
        let clock = Clock { now: 1_796_396_400, offset: 0 };
        for filter in Filter::ALL {
            assert!(!build_rows(&inbox.messages, filter, false, clock).is_empty());
        }
        let grouped = build_rows(&inbox.messages, Filter::All, true, clock);
        assert!(grouped.iter().any(|r| r.count > 1), "uma conversa agrupada");
    }

    #[test]
    fn uids_are_unique_and_newest_is_highest() {
        let inbox = &caches(0)[0];
        assert_eq!(inbox.messages[0].uid, inbox.messages.len() as u32);
        assert_eq!(inbox.messages.last().unwrap().uid, 1);
    }

    #[test]
    fn folders_include_the_known_kinds() {
        let titles: Vec<String> = folders().into_iter().map(|f| f.title).collect();
        assert_eq!(titles[0], "caixa de entrada");
        assert!(titles.contains(&"itens enviados".to_string()));
        assert!(titles.contains(&"Viagens".to_string()));
    }
}
