<script lang="ts">
  import { BASES, PERIODS, type Answer, type Basis, type Period } from "$lib/backend";
  import { words } from "$lib/texts/index.svelte";
  import Select from "$lib/ui/Select.svelte";
  import TextField from "$lib/ui/TextField.svelte";
  import { centsOf, currenciesFor, payOf, salaryOf, type Pay } from "./editor";

  interface Props {
    label: string;
    value: Answer | null;
    country: string | null;
    turn: number;
    /** The last salary could not be stored, so the same one can be given again. */
    isRefused: boolean;
    onanswer: (answer: Answer | null) => void;
  }

  const { label, value, country, turn, isRefused, onanswer }: Props = $props();
  const t = $derived(words.t.answers.salary);

  /** The parts belong to the person until they are a whole salary. */
  let draft = $state.raw<{ readonly pay: Pay; readonly turn: number }>();
  const pay = $derived(draft?.turn === turn ? draft.pay : payOf(value, country));
  let hasLeft = $state(false);
  const isBad = $derived(hasLeft && pay.amount.trim() !== "" && centsOf(pay.amount) === undefined);
  const isUnfinished = $derived(
    draft?.turn === turn && draft.pay.amount.trim() !== "" && salaryOf(draft.pay) === undefined,
  );
  const missing = $derived.by(() => {
    if (isBad) return t.badAmount;
    if (centsOf(pay.amount) === undefined) return "";
    if (pay.currency === "") return t.needsCurrency;
    return pay.basis === "" ? t.needsBasis : "";
  });

  const currencies = $derived.by(() => {
    const names = new Intl.DisplayNames(words.locale, { type: "currency" });
    return currenciesFor(pay.currency).map((code) => ({
      value: code,
      label: `${code}, ${names.of(code) ?? code}`,
      short: code,
    }));
  });

  function change(parts: Partial<Pay>): void {
    draft = { pay: { ...pay, ...parts }, turn };
  }

  /** Gives the salary when it is whole, or takes it away when the amount is empty. */
  function finish(): void {
    if (draft?.turn !== turn && !isRefused) return;
    const salary = salaryOf(pay);
    if (salary) onanswer(salary);
    else if (pay.amount.trim() === "") onanswer(null);
    else return;
    draft = undefined;
  }

  function choose(parts: Partial<Pay>): void {
    change(parts);
    if (pay.amount.trim() !== "") finish();
  }
</script>

<!-- An open line stays open while it has something that is not an answer yet. -->
<fieldset class="grid gap-1" data-unfinished={isUnfinished ? "" : undefined}>
  <legend class="pb-1 text-text-2">{label}</legend>
  <div class="flex flex-wrap items-start gap-2">
    <div class="w-32">
      <TextField
        label={t.amount}
        labelHidden
        inputmode="decimal"
        aria-invalid={isBad ? true : undefined}
        bind:value={
          () => pay.amount,
          (amount) => {
            change({ amount });
          }
        }
        onblur={() => {
          hasLeft = true;
          finish();
        }}
        onkeydown={(event) => {
          if (event.key !== "Enter") return;
          hasLeft = true;
          finish();
        }}
      />
    </div>
    <Select
      label={t.currency}
      labelHidden
      options={[...(pay.currency === "" ? [{ value: "", label: t.currency }] : []), ...currencies]}
      value={pay.currency}
      onselect={(currency: string) => {
        choose({ currency });
      }}
    />
    <Select
      label={t.period}
      labelHidden
      options={PERIODS.map((period) => ({ value: period, label: t.periods[period] }))}
      value={pay.period}
      onselect={(period: Period) => {
        choose({ period });
      }}
    />
    <Select
      label={t.basis}
      labelHidden
      options={[
        ...(pay.basis === "" ? [{ value: "" as const, label: t.basis }] : []),
        ...BASES.map((basis) => ({ value: basis, label: t.bases[basis] })),
      ]}
      value={pay.basis}
      onselect={(basis: Basis | "") => {
        choose({ basis });
      }}
    />
  </div>
  <p role="status" class="text-note text-text-2">
    {missing}
  </p>
</fieldset>
