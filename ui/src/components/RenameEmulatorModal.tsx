/**
 * `RenameEmulatorModal` — the modal dialog used to rename an AVD.
 */

import { Input, Modal, Typography } from 'antd';
import type React from 'react';
import { useCallback } from 'react';
import { Codicon } from './ui/index.js';

const INPUT_MARGIN_TOP_8_STYLE: React.CSSProperties = { marginTop: 8 };

/**
 * Props for the {@link RenameEmulatorModal} component.
 */
export interface RenameEmulatorModalProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Whether the modal is open. */
  open: boolean;
  /** Current input value. */
  value: string;
  /** Setter for the input value. */
  onChange: (value: string) => void;
  /** Submit handler (also bound to Enter in the input). */
  onSubmit: () => void;
  /** Cancel handler. */
  onCancel: () => void;
  /** Whether the rename request is in flight. */
  confirmLoading: boolean;
}

/**
 * Renders the rename-emulator modal.
 *
 * @param props - The {@link RenameEmulatorModalProps} for the component.
 * @returns The modal element.
 */
export function RenameEmulatorModal({
  t,
  open,
  value,
  onChange,
  onSubmit,
  onCancel,
  confirmLoading,
}: RenameEmulatorModalProps): React.ReactElement {
  const onValueChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => onChange(e.target.value),
    [onChange],
  );

  return (
    <Modal
      title={t('emulatorsRenameTitle')}
      open={open}
      onOk={onSubmit}
      onCancel={onCancel}
      okText={t('emulatorsRename')}
      cancelText={t('close')}
      confirmLoading={confirmLoading}
      closeIcon={<Codicon name="close" />}
    >
      <Typography.Text>{t('emulatorsRenameNewNameLabel')}</Typography.Text>
      <Input
        value={value}
        onChange={onValueChange}
        onPressEnter={onSubmit}
        autoFocus
        style={INPUT_MARGIN_TOP_8_STYLE}
      />
    </Modal>
  );
}
