use serde::{Deserialize, Serialize};

use crate::types::identified;

string_enum! {
    /// Verification status of a domain or of one of its DNS records.
    DomainStatus {
        NotStarted = "not_started",
        Pending = "pending",
        Verified = "verified",
        TemporaryFailure = "temporary_failure",
        Failed = "failed",
    }
}

string_enum! {
    /// TLS for outgoing mail.
    Tls {
        Opportunistic = "opportunistic",
        Enforced = "enforced",
    }
}

string_enum! {
    /// Which IPs a domain sends from.
    IpPool {
        Shared = "shared",
        Dedicated = "dedicated",
    }
}

string_enum! {
    /// What a DNS record is for.
    DnsRecordPurpose {
        Ownership = "ownership",
        Dkim = "dkim",
        Spf = "spf",
        Dmarc = "dmarc",
        Receiving = "receiving",
        Tracking = "tracking",
    }
}

string_enum! {
    /// The DNS record type.
    DnsRecordType {
        Txt = "TXT",
        Mx = "MX",
        Cname = "CNAME",
    }
}

/// A DNS record to publish for a domain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DnsRecord {
    /// What the record is for.
    pub record: DnsRecordPurpose,
    /// `TXT`, `MX` or `CNAME`.
    pub r#type: DnsRecordType,
    /// The host name.
    pub name: String,
    /// The value.
    pub value: String,
    /// MX priority.
    #[serde(deserialize_with = "crate::de::opt_int")]
    pub priority: Option<i64>,
    /// TTL.
    pub ttl: String,
    /// Whether isent found it.
    pub status: DomainStatus,
    /// Needed for the domain to verify.
    pub required: bool,
}

/// A sending domain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Domain {
    /// `"domain"`
    pub object: String,
    /// The domain's id.
    pub id: String,
    /// The domain name.
    pub name: String,
    /// Verification status.
    pub status: DomainStatus,
    /// The sending region, such as `us-east-1`.
    pub region: String,
    /// Sending is on.
    pub sending: bool,
    /// Receiving is on.
    pub receiving: bool,
    /// The DNS provider, when detected.
    pub dns_provider: Option<String>,
    /// Open tracking is on.
    pub open_tracking: bool,
    /// Click tracking is on.
    pub click_tracking: bool,
    /// TLS for outgoing mail.
    pub tls: Tls,
    /// Subdomain for branded tracking links.
    pub tracking_subdomain: Option<String>,
    /// MAIL FROM subdomain.
    pub return_path: String,
    /// Shared or dedicated IPs.
    pub ip_pool: IpPool,
    /// The dedicated IP, when `ip_pool` is `dedicated`.
    pub dedicated_ip_id: Option<String>,
    /// ISO 8601.
    pub created_at: String,
    /// ISO 8601.
    pub last_checked_at: Option<String>,
    /// ISO 8601.
    pub verified_at: Option<String>,
    /// The DNS records (not in lists).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub records: Option<Vec<DnsRecord>>,
}

identified!(Domain);

/// `domains().create()`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CreateDomainRequest {
    /// The domain name, such as `mail.acme.com`.
    pub name: String,
    /// A sending region, such as `us-east-1` (the default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<String>,
    /// MAIL FROM subdomain. Default `send`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub return_path: Option<String>,
    /// Track opens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_tracking: Option<bool>,
    /// Track clicks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub click_tracking: Option<bool>,
    /// TLS for outgoing mail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tls: Option<Tls>,
    /// Subdomain for branded open and click tracking links, such as `links`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tracking_subdomain: Option<String>,
    /// Receive email on this domain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiving: Option<bool>,
}

impl CreateDomainRequest {
    /// Add this domain.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into(), ..Self::default() }
    }
}

setters!(CreateDomainRequest {
    region: String,
    return_path: String,
    open_tracking: bool,
    click_tracking: bool,
    tls: Tls,
    tracking_subdomain: String,
    receiving: bool,
});

/// `domains().update()`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct UpdateDomainRequest {
    /// Track opens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_tracking: Option<bool>,
    /// Track clicks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub click_tracking: Option<bool>,
    /// TLS for outgoing mail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tls: Option<Tls>,
    /// Subdomain for branded open and click tracking links. `Some(None)` sends `null`, which removes it.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub tracking_subdomain: Option<Option<String>>,
    /// Sending on or off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sending: Option<bool>,
    /// Receiving on or off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receiving: Option<bool>,
    /// Send from the shared pool or the team's dedicated IP in the domain's region.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ip_pool: Option<IpPool>,
    /// A dedicated IP of this team in the domain's region. `Some(None)` sends `null`.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "crate::de::nullable")]
    pub dedicated_ip_id: Option<Option<String>>,
}

impl UpdateDomainRequest {
    /// No changes yet; add them with the setters.
    pub fn new() -> Self {
        Self::default()
    }
}

setters!(UpdateDomainRequest {
    open_tracking: bool,
    click_tracking: bool,
    tls: Tls,
    sending: bool,
    receiving: bool,
    ip_pool: IpPool,
} nullable {
    tracking_subdomain / clear_tracking_subdomain: String,
    dedicated_ip_id / clear_dedicated_ip_id: String,
});
