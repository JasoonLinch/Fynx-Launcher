import { Layers, Plus } from "lucide-react";
import { motion } from "motion/react";
import { EmptyState } from "@/components/common/EmptyState";
import { GlassButton } from "@/components/glass";
import { GroupCard } from "@/components/groups/GroupCard";
import { GroupEditModal } from "@/components/groups/GroupEditModal";
import { PageHeader } from "@/components/layout/PageHeader";
import { useT } from "@/i18n";
import { staggerContainer } from "@/lib/motion";
import { useAccounts } from "@/stores/accounts";
import { useGroups } from "@/stores/groups";

/** Daftar group (kartu warna), anggota, join mode, Launch / Kill group (spec §12.7). */
export default function GroupsPage() {
  const t = useT();
  const groups = useAccounts((s) => s.groups);
  const status = useAccounts((s) => s.status);
  const add = (
    <GlassButton variant="primary" onClick={() => useGroups.getState().openEdit("new")}>
      <Plus size={15} aria-hidden />
      {t("groups.new")}
    </GlassButton>
  );

  return (
    <>
      <PageHeader
        title={t("page.groups.title")}
        subtitle={t("page.groups.subtitle")}
        actions={groups.length > 0 ? add : undefined}
      />
      <motion.div variants={staggerContainer} initial="hidden" animate="show" className="pb-8">
        {status === "ready" && groups.length === 0 ? (
          <EmptyState
            icon={Layers}
            title={t("page.groups.emptyTitle")}
            body={t("page.groups.emptyBody")}
            actions={add}
          />
        ) : (
          <div className="grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-4">
            {groups.map((g) => (
              <GroupCard key={g.id} group={g} />
            ))}
          </div>
        )}
      </motion.div>
      <GroupEditModal />
    </>
  );
}
