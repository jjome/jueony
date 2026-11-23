import {createFileActions, type FileTab, type DocumentFileActionsOptions} from '../modules/document-files/public/index.ts';

export function createDocumentFileActions<Tab extends FileTab<FileSystemFileHandle>>(
  options: Omit<DocumentFileActionsOptions<FileSystemFileHandle,Tab>,'sameEntry'|'readFile'> &
    Partial<Pick<DocumentFileActionsOptions<FileSystemFileHandle,Tab>,'sameEntry'>>,
) {
  return createFileActions<FileSystemFileHandle,Tab>({...options,
    sameEntry:options.sameEntry??((left,right)=>left.isSameEntry(right)),
    readFile:handle=>handle.getFile(),
  });
}
