import type {CrossReferenceFieldB093} from '../rhwp/cross-reference-b093.ts';

type ReferenceChoice = {key: string; label: string; page: string; currentPage?: string};

function showBookmarkPageReferenceDialog(options: {
  id: string;
  title: string;
  submitLabel: string;
  editablePage: boolean;
  choices: readonly ReferenceChoice[];
  apply: (dialog: HTMLDialogElement, key: string, page: string, useCurrentPage: boolean) => void;
}): void {
  const dialog = document.createElement('dialog');
  dialog.id = options.id;
  dialog.className = 'jueony-page-dialog';
  Object.assign(dialog.style, {
    boxSizing: 'border-box',
    width: 'min(26rem, calc(100vw - 1.5rem))',
    maxHeight: 'calc(100dvh - 1.5rem)',
    overflow: 'auto',
    margin: 'auto',
    padding: '0.75rem',
    overflowWrap: 'anywhere',
  });
  const title = document.createElement('h2');
  title.id = `${dialog.id}-title`;
  title.textContent = options.title;
  dialog.setAttribute('aria-labelledby', title.id);

  const form = document.createElement('form');
  const select = document.createElement('select');
  select.name = 'reference';
  select.required = true;
  if (!options.editablePage && options.choices.length > 1) {
    const placeholder = document.createElement('option');
    placeholder.value = '';
    placeholder.textContent = '책갈피를 선택하세요';
    placeholder.disabled = true;
    placeholder.selected = true;
    select.append(placeholder);
  }
  for (const choice of options.choices) {
    const option = document.createElement('option');
    option.value = choice.key;
    option.textContent = choice.label;
    select.append(option);
  }
  const input = document.createElement('input');
  input.name = 'page';
  input.inputMode = 'numeric';
  input.pattern = '[1-9][0-9]{0,8}';
  input.maxLength = 9;
  input.required = true;
  input.readOnly = !options.editablePage;

  const fieldLabel = document.createElement('label');
  fieldLabel.append(options.editablePage ? '상호참조 ' : '대상 책갈피 ', select);
  const pageLabel = document.createElement('label');
  pageLabel.append('표시할 쪽 번호 ', input);
  for (const [label, control] of [[fieldLabel, select], [pageLabel, input]] as const) {
    label.style.display = 'block';
    label.style.marginBlock = '0.5rem';
    Object.assign(control.style, {display: 'block', width: '100%', minWidth: '0', boxSizing: 'border-box'});
  }
  const status = document.createElement('p');
  status.setAttribute('role', 'status');
  const submit = document.createElement('button');
  submit.type = 'submit';
  submit.textContent = options.submitLabel;
  const selected = () => options.choices.find(choice => choice.key === select.value);
  let useCurrentPage = false;
  const refresh = document.createElement('button');
  refresh.type = 'button';
  refresh.textContent = '책갈피의 현재 쪽 번호 가져오기';
  refresh.onclick = () => {
    const page = selected()?.currentPage;
    if (page) {
      input.value = page;
      useCurrentPage = true;
    }
  };
  input.oninput = () => { useCurrentPage = false; };
  function updateInput() {
    const choice = selected();
    select.title = choice?.label ?? '';
    input.value = choice?.page ?? '';
    submit.disabled = !choice;
    refresh.disabled = !choice?.currentPage;
    useCurrentPage = false;
  }
  select.onchange = updateInput;
  updateInput();
  const cancel = document.createElement('button');
  cancel.type = 'button';
  cancel.textContent = '취소';
  cancel.onclick = () => dialog.close();
  form.onsubmit = event => {
    event.preventDefault();
    try {
      const choice = selected();
      if (!choice) throw new Error('대상을 선택하세요.');
      options.apply(dialog, choice.key, options.editablePage ? input.value : choice.page, useCurrentPage);
      dialog.close();
    } catch (error) {
      status.textContent = error instanceof Error ? error.message : String(error);
    }
  };
  dialog.addEventListener('close', () => dialog.remove(), {once: true});
  form.append(fieldLabel, pageLabel);
  if (options.editablePage && options.choices.some(choice => choice.currentPage)) form.append(refresh);
  form.append(status, submit, cancel);
  dialog.append(title, form);
  document.body.append(dialog);
  dialog.showModal();
  select.focus();
}

export function showUpdateBookmarkPageReference(
  fields: readonly CrossReferenceFieldB093[],
  currentPage: (field: CrossReferenceFieldB093) => string | undefined,
  apply: (dialog: HTMLDialogElement, fieldId: number, page: string, useCurrentPage: boolean) => void,
): void {
  showBookmarkPageReferenceDialog({
    id: 'jueony-bookmark-page-reference', title: '책갈피 상호참조 쪽 번호 변경', submitLabel: '변경', editablePage: true,
    choices: fields.map(field => ({
      key: String(field.fieldId),
      label: `${field.targetName} · ${field.section + 1}구역 ${field.paragraph + 1}문단 ${field.start + 1}번째 글자`,
      page: field.displayText,
      currentPage: currentPage(field),
    })),
    apply: (dialog, key, page, useCurrentPage) => apply(dialog, Number(key), page, useCurrentPage),
  });
}

export function showInsertBookmarkPageReference(
  bookmarks: readonly {name: string; page: number}[],
  apply: (dialog: HTMLDialogElement, bookmarkName: string, page: string) => void,
): void {
  showBookmarkPageReferenceDialog({
    id: 'jueony-insert-bookmark-page-reference', title: '책갈피 상호참조 넣기', submitLabel: '넣기', editablePage: false,
    choices: bookmarks.map(bookmark => ({key: bookmark.name, label: bookmark.name, page: String(bookmark.page)})),
    apply,
  });
}
