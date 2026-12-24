import { useEffect, useState } from "react";
import { t } from "./i18n";
import type { PaneProps } from "./Settings";
import { Mark } from "./marks";
import { Chip, Group, NavBar, Row } from "./ui";

type Discovery = { issuer: string; authorization_endpoint: string; scopes_supported?: string[] };
type Jwks = { keys: { kid: string; alg: string; crv: string }[] };

/** The install itself: its address, how apps sign in, the key they trust. */
export function Server({ me }: PaneProps) {
  useEffect(() => {
    document.title = t("server.doc", "Server · OwnWing");
  }, []);
  const oidc = useJson<Discovery>("/.well-known/openid-configuration");
  const jwks = useJson<Jwks>("/.well-known/jwks.json");
  const key = jwks?.keys[0];
  return (
    <>
      <NavBar art={<Mark kind="home" size={72} />} title={t("settings.server", "Server")} sub={t("server.tagline", "Your agentic private cloud.")} />
      <Group head={t("server.this", "This server")} foot={t("server.this.foot", "Your OwnWing account is the one sign-in for every OwnWing app and phone. It runs on your server, and nothing it keeps leaves it.")}>
        <Row icon={<Chip glyph="globe" />} title={t("server.address", "Address")} value={<bdi dir="ltr">{location.host}</bdi>} />
        <Row icon={<Chip glyph="key" />} title={t("server.issuer", "Issuer")} value={oidc?.issuer.replace(/^https?:\/\//, "") ?? "…"} />
        <Row icon={<Chip glyph="lock" />} title={t("server.signin", "Sign-in")} value="OpenID Connect" />
        {key && <Row icon={<Chip glyph="shield" />} title={t("server.key", "Signing key")} value={<code>{key.kid}</code>} />}
        {me.apps && <Row icon={<Chip glyph="apps" />} title={t("server.your_apps", "Your apps")} value={String(me.apps.length)} href="/" />}
      </Group>
      <Group head={t("server.dev", "For developers")} foot={t("server.dev.foot", "What an app reads to sign people in with OwnWing, and the public key it checks every token with.")}>
        <Row icon={<Chip glyph="code" />} title={t("server.oidc", "OpenID configuration")} href="/.well-known/openid-configuration" external />
        <Row icon={<Chip glyph="key" />} title={t("server.jwks", "Public keys (JWKS)")} href="/.well-known/jwks.json" external />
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
