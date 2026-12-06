import { useEffect, useState } from "react";
import { t } from "./i18n";
import type { PaneProps } from "./Settings";
import { Chip, FullLogo, Group, NavBar, Row } from "./ui";

type Discovery = { issuer: string; authorization_endpoint: string; scopes_supported?: string[] };
type Jwks = { keys: { kid: string; alg: string; crv: string }[] };

/** The install itself: its address, how apps sign in, the key they trust. With the full logo, as an
 * about page has it. */
export function Server({ me }: PaneProps) {
  useEffect(() => {
    document.title = t("server.doc", "Server · OwnWing ID");
  }, []);
  const oidc = useJson<Discovery>("/.well-known/openid-configuration");
  const jwks = useJson<Jwks>("/.well-known/jwks.json");
  const key = jwks?.keys[0];
  return (
    <>
      <NavBar title={<span className="sr">{t("settings.server", "Server")}</span>} />
      <header className="hero" style={{ paddingTop: 8, paddingBottom: 28 }}>
        <FullLogo width={132} />
        <p className="footnote">{t("server.tagline", "Your agentic private cloud.")}</p>
      </header>
      <Group head={t("server.this", "This server")} foot={t("server.this.foot", "OwnWing ID is the one sign-in for every OwnWing app and the iPhone. It runs on your server, and nothing it keeps leaves it.")}>
        <Row icon={<Chip glyph="globe" color="blue" />} title={t("server.address", "Address")} value={<bdi dir="ltr">{location.host}</bdi>} />
        <Row icon={<Chip glyph="key" color="cyan" />} title={t("server.issuer", "Issuer")} value={oidc?.issuer.replace(/^https?:\/\//, "") ?? "…"} />
        <Row icon={<Chip glyph="lock" color="green" />} title={t("server.signin", "Sign-in")} value="OpenID Connect" />
        {key && <Row icon={<Chip glyph="shield" color="gray" />} title={t("server.key", "Signing key")} value={<code>{key.kid}</code>} />}
        {me.apps && <Row icon={<Chip glyph="apps" color="indigo" />} title={t("server.your_apps", "Your apps")} value={String(me.apps.length)} href="/" />}
      </Group>
      <Group head={t("server.dev", "For developers")} foot={t("server.dev.foot", "What an app reads to sign people in with OwnWing ID, and the public key it checks every token with.")}>
        <Row icon={<Chip glyph="code" color="gray" />} title={t("server.oidc", "OpenID configuration")} href="/.well-known/openid-configuration" external />
        <Row icon={<Chip glyph="key" color="gray" />} title={t("server.jwks", "Public keys (JWKS)")} href="/.well-known/jwks.json" external />
      </Group>
    </>
  );
}

/** A public JSON document (the discovery document, the key set): plain JSON, not the API's envelope. */
function useJson<T>(path: string): T | null {
  const [v, setV] = useState<T | null>(null);
  useEffect(() => {
    void fetch(path).then((r) => (r.ok ? r.json() : null)).then((j) => setV(j as T | null)).catch(() => undefined);
  }, [path]);
  return v;
}
