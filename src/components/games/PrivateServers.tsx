import { Crown, Loader2, Pencil, Plus, PowerOff, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { GlassButton, GlassChip, GlassInput, GlassModal, GlassSelect } from "@/components/glass";
import { useT } from "@/i18n";
import { api, errorMessage } from "@/lib/tauri";
import { accountName, useAccounts } from "@/stores/accounts";
import { confirm } from "@/stores/confirm";
import { toast } from "@/stores/toast";
import type { GameDetail, PrivateServer } from "@/types/models";
import { PlayWithAccount } from "./PlayWithAccount";
import { ServerRow } from "./PublicServers";

const NAME_MAX = 50;

function RenameModal({
  server,
  accountId,
  onClose,
  onDone,
}: {
  server: PrivateServer;
  accountId: string;
  onClose: () => void;
  onDone: () => void;
}) {
  const t = useT();
  const [name, setName] = useState(server.name);
  const [busy, setBusy] = useState(false);
  const valid = name.trim() !== "" && name.trim().length <= NAME_MAX;
  const save = async () => {
    setBusy(true);
    try {
      await api.updatePrivateServer(accountId, server.vipServerId, name.trim(), null);
      toast.success(t("servers.renamed"));
      onDone();
      onClose();
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    } finally {
      setBusy(false);
    }
  };
  return (
    <GlassModal
      open
      size="sm"
      onClose={onClose}
      title={t("servers.renameTitle")}
      closeLabel={t("action.close")}
      footer={
        <>
          <GlassButton variant="ghost" onClick={onClose}>
            {t("action.cancel")}
          </GlassButton>
          <GlassButton variant="primary" disabled={!valid || busy} onClick={() => void save()}>
            {t("action.save")}
          </GlassButton>
        </>
      }
    >
      <GlassInput
        label={t("servers.name")}
        value={name}
        maxLength={NAME_MAX}
        hint={t("servers.nameHint", { n: NAME_MAX })}
        onChange={(e) => setName(e.target.value)}
        data-autofocus
      />
    </GlassModal>
  );
}

function BuyModal({ game, onClose, onDone }: { game: GameDetail; onClose: () => void; onDone: () => void }) {
  const t = useT();
  const accounts = useAccounts((s) => s.accounts);
  const [accountId, setAccountId] = useState(accounts[0]?.id ?? "");
  const [name, setName] = useState("");
  const [price, setPrice] = useState<number | null | undefined>(undefined);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    api
      .privateServerOffer(game.placeId)
      .then((o) => alive && setPrice(o.price))
      .catch(() => alive && setPrice(null));
    return () => {
      alive = false;
    };
  }, [game.placeId]);

  const account = accounts.find((a) => a.id === accountId);
  const valid =
    account !== undefined &&
    typeof price === "number" &&
    name.trim() !== "" &&
    name.trim().length <= NAME_MAX;

  const buy = async () => {
    if (!account || typeof price !== "number") return;
    // Konfirmasi wajib: sebut harga & akun (spec §6.5, §12.10).
    const ok = await confirm({
      title: t("servers.buyConfirmTitle"),
      body: t("servers.buyConfirmBody", { price, account: accountName(account), game: game.name }),
      confirmLabel: t("servers.buyConfirm", { price }),
      danger: true,
    });
    if (!ok) return;
    setBusy(true);
    try {
      await api.buyPrivateServer(account.id, game.universeId, name.trim(), price);
      toast.success(t("servers.bought"));
      onDone();
      onClose();
    } catch (err) {
      toast.error(t("servers.buyFailed"), errorMessage(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <GlassModal
      open
      onClose={onClose}
      title={t("servers.buyTitle")}
      description={game.name}
      closeLabel={t("action.close")}
      footer={
        <>
          <GlassButton variant="ghost" onClick={onClose}>
            {t("action.cancel")}
          </GlassButton>
          <GlassButton variant="primary" disabled={!valid || busy} onClick={() => void buy()}>
            {typeof price === "number" ? t("servers.buyFor", { price }) : t("servers.buy")}
          </GlassButton>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        <div className="flex items-center gap-2">
          <span className="text-sm text-fg-2">{t("servers.price")}</span>
          {price === undefined ? (
            <Loader2 size={14} className="animate-spin text-fg-3" aria-label={t("servers.loading")} />
          ) : price === null ? (
            <GlassChip tone="warning">{t("servers.notForSale")}</GlassChip>
          ) : (
            <GlassChip tone="accent">
              {price === 0 ? t("servers.free") : t("servers.robux", { price })}
            </GlassChip>
          )}
        </div>
        <GlassSelect
          label={t("servers.buyAccount")}
          value={accountId}
          onChange={(e) => setAccountId(e.target.value)}
        >
          {accounts.map((a) => (
            <option key={a.id} value={a.id}>
              {accountName(a)}
            </option>
          ))}
        </GlassSelect>
        <GlassInput
          label={t("servers.name")}
          value={name}
          maxLength={NAME_MAX}
          hint={t("servers.nameHint", { n: NAME_MAX })}
          onChange={(e) => setName(e.target.value)}
        />
        <p className="text-xs text-fg-3">{t("servers.buyNote")}</p>
      </div>
    </GlassModal>
  );
}

/** Private server yang bisa dimasuki akun terpilih: join, rename, nonaktifkan, beli baru. */
export function PrivateServers({ game }: { game: GameDetail }) {
  const t = useT();
  const accounts = useAccounts((s) => s.accounts);
  const [accountId, setAccountId] = useState(
    () => accounts.find((a) => a.isMain)?.id ?? accounts[0]?.id ?? "",
  );
  const [list, setList] = useState<PrivateServer[] | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [renaming, setRenaming] = useState<PrivateServer | null>(null);
  const [buying, setBuying] = useState(false);

  // Hanya set state di callback promise (aman dipanggil dari effect).
  const fetchList = useCallback(() => {
    if (!accountId) return;
    api
      .privateServers(accountId, game.placeId)
      .then((l) => {
        setList(l);
        setError(null);
      })
      .catch((err: unknown) => {
        setList(null);
        setError(errorMessage(err));
      })
      .finally(() => setLoading(false));
  }, [accountId, game.placeId]);

  useEffect(() => fetchList(), [fetchList]);

  const load = () => {
    setLoading(true);
    setError(null);
    fetchList();
  };

  const deactivate = async (s: PrivateServer) => {
    const ok = await confirm({
      title: t("servers.deactivateTitle", { name: s.name }),
      body: t("servers.deactivateBody"),
      confirmLabel: t("servers.deactivate"),
      danger: true,
    });
    if (!ok) return;
    try {
      await api.updatePrivateServer(accountId, s.vipServerId, null, false);
      toast.success(t("servers.deactivated"));
      load();
    } catch (err) {
      toast.error(t("toast.actionFailed"), errorMessage(err));
    }
  };

  if (accounts.length === 0) return <p className="text-sm text-fg-3">{t("games.noAccounts")}</p>;

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap items-end gap-2">
        <GlassSelect
          label={t("servers.viewAs")}
          className="w-56"
          value={accountId}
          onChange={(e) => {
            setLoading(true);
            setList(null);
            setAccountId(e.target.value);
          }}
        >
          {accounts.map((a) => (
            <option key={a.id} value={a.id}>
              {accountName(a)}
            </option>
          ))}
        </GlassSelect>
        <GlassButton variant="ghost" disabled={loading} onClick={load}>
          <RefreshCw size={14} aria-hidden />
          {t("servers.refresh")}
        </GlassButton>
        <span className="flex-1" />
        <GlassButton onClick={() => setBuying(true)}>
          <Plus size={14} aria-hidden />
          {t("servers.buyTitle")}
        </GlassButton>
      </div>
      {error && <p className="text-sm text-danger">{error}</p>}
      {loading && (
        <p className="flex items-center gap-2 text-sm text-fg-3">
          <Loader2 size={14} className="animate-spin" aria-hidden />
          {t("servers.loading")}
        </p>
      )}
      {!loading && list?.length === 0 && <p className="text-sm text-fg-3">{t("servers.noPrivate")}</p>}
      <ul className="flex flex-col gap-2">
        {list?.map((s) => (
          <ServerRow key={s.vipServerId} players={s.playing} max={s.maxPlayers}>
            <div className="min-w-0 flex-1">
              <p className="flex items-center gap-1.5 truncate text-sm font-medium text-fg">
                {s.owned && (
                  <Crown size={13} className="shrink-0 text-warning" aria-label={t("servers.owned")} />
                )}
                {s.name || t("servers.unnamed")}
              </p>
              {s.ownerName && (
                <p className="truncate text-xs text-fg-3">{t("servers.owner", { name: s.ownerName })}</p>
              )}
            </div>
            {s.owned && (
              <>
                <GlassButton
                  size="sm"
                  variant="ghost"
                  aria-label={t("servers.renameTitle")}
                  onClick={() => setRenaming(s)}
                >
                  <Pencil size={13} aria-hidden />
                </GlassButton>
                <GlassButton
                  size="sm"
                  variant="ghost"
                  aria-label={t("servers.deactivate")}
                  onClick={() => void deactivate(s)}
                >
                  <PowerOff size={13} aria-hidden />
                </GlassButton>
              </>
            )}
            <PlayWithAccount
              size="sm"
              variant="default"
              label={t("servers.join")}
              disabled={!s.accessCode}
              target={{ kind: "private_access", placeId: game.placeId, code: s.accessCode }}
            />
          </ServerRow>
        ))}
      </ul>
      {renaming && (
        <RenameModal
          server={renaming}
          accountId={accountId}
          onClose={() => setRenaming(null)}
          onDone={load}
        />
      )}
      {buying && <BuyModal game={game} onClose={() => setBuying(false)} onDone={load} />}
    </div>
  );
}
