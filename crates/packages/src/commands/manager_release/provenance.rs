use sigstore_verify::{
    VerificationPolicy, Verifier,
    trust_root::{SIGSTORE_PRODUCTION_TRUSTED_ROOT, TrustedRoot},
    types::{Bundle, SignatureContent, Statement},
};
use std::io;

const REPO: &str = "https://github.com/PixelmonPRO/Java-Version-Manager";

pub(super) fn verify(
    archive: &[u8],
    digest: &str,
    name: &str,
    reference: &str,
    response: &[u8],
) -> io::Result<()> {
    let json: serde_json::Value = serde_json::from_slice(response)?;
    let attestations = json
        .get("attestations")
        .and_then(serde_json::Value::as_array)
        .ok_or(io::ErrorKind::InvalidData)?;
    let root =
        TrustedRoot::from_json(SIGSTORE_PRODUCTION_TRUSTED_ROOT).map_err(io::Error::other)?;
    let verifier = Verifier::new(&root).map_err(io::Error::other)?;
    let signer = format!("{REPO}/.github/workflows/build.yml@{reference}");
    let policy = VerificationPolicy::new(signer, "https://token.actions.githubusercontent.com");
    for record in attestations.iter().take(10) {
        let Some(value) = record.get("bundle") else {
            continue;
        };
        let Ok(bundle) = serde_json::from_value::<Bundle>(value.clone()) else {
            continue;
        };
        let SignatureContent::DsseEnvelope(envelope) = &bundle.content else {
            continue;
        };
        let Ok(statement) = serde_json::from_slice::<Statement>(envelope.payload.as_bytes()) else {
            continue;
        };
        if statement.type_ != "https://in-toto.io/Statement/v1"
            || statement.predicate_type != "https://slsa.dev/provenance/v1"
            || !statement.subject.iter().any(|subject| {
                subject.name == name
                    && subject
                        .digest
                        .sha256
                        .as_ref()
                        .is_some_and(|hash| hash.to_hex() == digest)
            })
        {
            continue;
        }
        let Ok(result) = verifier.verify_reader(archive, &bundle, &policy) else {
            continue;
        };
        let Some(certificate) = result.certificate() else {
            continue;
        };
        let claims = &certificate.ci_claims;
        if claims.source_repository_uri.as_deref() == Some(REPO)
            && claims.source_repository_identifier.as_deref() == Some("1052577324")
            && claims.source_repository_owner_identifier.as_deref() == Some("26658563")
            && claims.source_repository_ref.as_deref() == Some(reference)
            && claims.build_trigger.as_deref() == Some("push")
            && claims.build_config_uri.as_deref()
                == Some(&format!("{REPO}/.github/workflows/release.yml@{reference}"))
            && claims.build_config_digest == claims.source_repository_digest
            && claims.runner_environment.as_deref() == Some("github-hosted")
            && claims.build_signer_digest.is_some()
            && claims.build_signer_digest == claims.source_repository_digest
        {
            return Ok(());
        }
    }
    Err(io::ErrorKind::InvalidData.into())
}
