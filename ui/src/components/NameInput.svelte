<script lang="ts">
  import { untrack } from 'svelte';

  /** 名前を、出ている所で書き換える欄。Enter か Tab か、ほかの所を押すと決まる。Escape か、空のままなら、変えない（null）。blank なら、空にもできる。 */
  let { label, value, blank = false, onDone }: { label: string; value: string; blank?: boolean; onDone: (value: string | null) => void } = $props();
  let text = $state(untrack(() => value));
  let finished = false;
  let form: HTMLFormElement;

  function finish(kept: boolean) {
    if (finished) return;
    finished = true;
    onDone(kept && (blank || text.trim()) && text !== value ? text : null);
  }
  function onkeydown(event: KeyboardEvent) {
    // 並べ替えなど、行のキーにしない
    event.stopPropagation();
    // 日本語の変換のキーでは、終わらない（WebKit では、isComposing が先に false になり、keyCode の 229 だけが残る）
    if (event.isComposing || event.keyCode === 229 || !['Escape', 'Tab'].includes(event.key)) return;
    event.preventDefault();
    finish(event.key === 'Tab');
  }
  /** 押さずに離れるのは、開いたばかりのターミナルなどが取ったとき。取り返す */
  const keep = ({ currentTarget }: FocusEvent) => setTimeout(() => !finished && document.hasFocus() && (currentTarget as HTMLElement).focus());
  const start = (input: HTMLInputElement) => {
    input.focus();
    input.select();
  };
</script>

<svelte:window onpointerdowncapture={({ target }) => form.contains(target as Node) || finish(true)} />
<!-- Enter は form の送信で受ける（日本語の変換を確定する Enter では送信されない） -->
<form
  bind:this={form}
  onsubmit={(event) => {
    event.preventDefault();
    finish(true);
  }}
>
  <input {@attach start} aria-label={label} bind:value={text} onblur={keep} {onkeydown} autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck={false} />
</form>

<style>
  form {
    display: block;
  }

  input {
    box-sizing: border-box;
    width: 100%;
    padding: 0;
    border: 0;
    outline: none;
    background: none;
    color: inherit;
    font: inherit;
  }
</style>
