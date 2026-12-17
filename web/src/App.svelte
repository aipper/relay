<script lang="ts">
  import { onMount } from "svelte";
  import { relay } from "./lib/stores/relay-store.svelte";
  import { parseHashRoute } from "./lib/stores/utils";
  import LoginPage from "./lib/pages/LoginPage.svelte";
  import PairPage from "./lib/pages/PairPage.svelte";
  import SessionsPage from "./lib/pages/SessionsPage.svelte";
  import LaunchPage from "./lib/pages/LaunchPage.svelte";
  import SettingsPage from "./lib/pages/SettingsPage.svelte";
  import PageShell from "./lib/pages/PageShell.svelte";
  import InputModal from "./lib/components/InputModal.svelte";
  import ApprovalModal from "./lib/components/ApprovalModal.svelte";
  import StopConfirmModal from "./lib/components/StopConfirmModal.svelte";

  let lastSeenApprovalRequest: Record<string, string> = {};
  let lastSeenPromptRequest: Record<string, string> = {};

  onMount(() => {
    if (typeof window === "undefined") return;
    const mq = window.matchMedia("(max-width: 640px)");
    const apply = () => { relay.isMobile = mq.matches; };
    apply();
    mq.addEventListener("change", apply);

    let stopped = false;
    let inFlight = false;
    const timer = setInterval(async () => {
      if (stopped || inFlight) return;
      if (!relay.authenticated || relay.status === "connected" || relay.status === "checking" || relay.status === "connecting") return;
      inFlight = true;
      try {
        await Promise.all([relay.refreshHosts(), relay.refreshRuns(), relay.refreshProjects()]);
      } finally { inFlight = false; }
    }, 10000);

    const handleRoute = () => {
      const route = parseHashRoute(window.location.hash);
      relay.handleRoute(route);
      if (route.name !== "pair" && !relay.authenticated && !relay.sessionChecked) {
        void relay.bootstrap();
      }
    };

    void relay.initPush();
    handleRoute();
    window.addEventListener("hashchange", handleRoute);

    return () => {
      stopped = true;
      clearInterval(timer);
      mq.removeEventListener("change", apply);
      window.removeEventListener("hashchange", handleRoute);
    };
  });

  $effect(() => {
    if (relay.selectedRunId && relay.authenticated && relay.status === "connected") {
      relay.subscribeToRun(relay.selectedRunId);
    }
  });

  $effect(() => {
    const a = relay.selectedAwaiting;
    const focusReq = relay.approvalFocusRequest;
    if (!relay.selectedRunId || !a) return;

    if (relay.awaitingIsApproval(a)) {
      const key = (a.request_id ?? a.op_tool ?? "").trim();
      const deepMatch = Boolean(focusReq) && (focusReq === "*" || (key !== "" && key === focusReq));
      if ((!relay.approvalModalOpen && key && lastSeenApprovalRequest[relay.selectedRunId] !== key) || deepMatch) {
        if (key) lastSeenApprovalRequest = { ...lastSeenApprovalRequest, [relay.selectedRunId]: key };
        relay.approvalModalShowArgs = deepMatch;
        relay.approvalModalOpen = true;
        if (deepMatch) relay.approvalFocusRequest = "";
      }
    }

    if (relay.awaitingIsPrompt(a) && !relay.inputModalOpen) {
      const key = (a.request_id ?? "").trim();
      if (key && lastSeenPromptRequest[relay.selectedRunId] !== key) {
        lastSeenPromptRequest = { ...lastSeenPromptRequest, [relay.selectedRunId]: key };
        relay.inputModalText = "";
        relay.inputModalOpen = true;
      }
    }
  });

  $effect(() => {
    if (relay.approvalModalOpen && (!relay.selectedAwaiting || !relay.awaitingIsApproval(relay.selectedAwaiting))) {
      relay.approvalModalOpen = false;
    }
  });

  const showLogin = $derived(!relay.authenticated && !relay.pairingRoute);
  const currentView = $derived(relay.authenticated ? relay.view : "login");
</script>

{#if relay.pairingRoute}
  <PairPage />
{:else if showLogin}
  <LoginPage />
{:else}
  <PageShell>
    {#if currentView === "sessions"}
      <SessionsPage />
    {:else if currentView === "start"}
      <LaunchPage />
    {:else if currentView === "settings"}
      <SettingsPage />
    {/if}
  </PageShell>
{/if}

<InputModal
  show={relay.inputModalOpen}
  bind:text={relay.inputModalText}
  selectedRunId={relay.selectedRunId}
  status={relay.status}
  onClose={() => relay.closeInputModal()}
  onSend={() => relay.sendInputModalText()}
  onQuickInput={(text: string) => relay.sendQuickInput(text)}
/>

<ApprovalModal
  show={relay.approvalModalOpen}
  selectedRunId={relay.selectedRunId}
  status={relay.status}
  awaiting={relay.selectedAwaiting}
  runTool={relay.selectedRun?.tool ?? ""}
  approvalForSession={relay.approvalForSession}
  bind:approvalAnswersJson={relay.approvalAnswersJson}
  showArgs={relay.approvalModalShowArgs}
  riskForOpTool={(name: string | null | undefined) => relay.riskForOpTool(name)}
  onClose={() => { relay.approvalModalOpen = false; relay.approvalModalShowArgs = false; }}
  onSendDecision={(d: string) => { relay.sendDecision(d); relay.approvalModalOpen = false; relay.approvalModalShowArgs = false; }}
  onSendAction={(a: string) => { relay.sendActionDecision(a); relay.approvalModalOpen = false; relay.approvalModalShowArgs = false; }}
  onToggleApprovalForSession={(v: boolean) => (relay.approvalForSession = v)}
  onAbortRun={() => relay.sendStop("term")}
/>

<StopConfirmModal
  show={relay.stopConfirmOpen}
  runId={relay.selectedRunId}
  status={relay.status}
  onClose={() => (relay.stopConfirmOpen = false)}
  onStop={(signal: string) => { relay.sendStop(signal); relay.stopConfirmOpen = false; }}
/>
