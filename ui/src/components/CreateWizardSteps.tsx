/**
 * `CreateWizardSteps` — the four step bodies of the "Create Emulator" modal:
 * system image table → device profile select → name input → review summary.
 */
import {
  Alert,
  Card,
  Input,
  Select,
  Skeleton,
  Space,
  Table,
  type TableColumnsType,
  Tag,
  Typography,
} from 'antd';
import type React from 'react';
import { useCallback, useMemo } from 'react';
import type { SystemImage } from '../hooks/useCreateEmulator.js';
import { Codicon, EmptyText } from './ui/index.js';
import { FULL_WIDTH_STYLE } from '../utils/styles.js';

const FIRST_WORD_RE = /^\S+/;

const MARGIN_TOP_8_STYLE: React.CSSProperties = { marginTop: 8 };
const MARGIN_TOP_12_STYLE: React.CSSProperties = { marginTop: 12 };
const NAME_HINT_STYLE: React.CSSProperties = {
  fontSize: 13,
  display: 'block',
  marginTop: 4,
};
const INSTALL_PROGRESS_STYLE: React.CSSProperties = {
  fontFamily: 'monospace',
  fontSize: 13,
  whiteSpace: 'pre-wrap',
};
const TABLE_SCROLL_Y: { y: string } = { y: '50vh' };
const SKELETON_AVATAR_CIRCLE: { size: 'small'; shape: 'circle' } = {
  size: 'small',
  shape: 'circle',
};
const SKELETON_TITLE_WIDTH: { width: string } = { width: '60%' };

type Translate = (key: string) => string;

// ─── Step 1: system image ─────────────────────────────────────────────────

/** Props for {@link StepSystemImage}. */
export interface StepSystemImageProps {
  t: Translate;
  images: SystemImage[];
  imagesLoading: boolean;
  imagesError: string | null;
  selectedImage: string | null;
  setSelectedImage: (path: string | null) => void;
  installing: boolean;
  installProgress: string;
}

/** Step 1 — pick an installed or downloadable system image. */
export function StepSystemImage({
  t,
  images,
  imagesLoading,
  imagesError,
  selectedImage,
  setSelectedImage,
  installing,
  installProgress,
}: StepSystemImageProps): React.ReactElement {
  const imageColumns = useMemo<TableColumnsType<SystemImage>>(
    () => [
      {
        title: t('emulatorsCreateImageApiLevel'),
        dataIndex: 'apiDisplay',
        key: 'apiDisplay',
        width: 100,
        render: (text: string) => <Typography.Text strong>{text}</Typography.Text>,
      },
      {
        title: t('emulatorsCreateImageLabel'),
        dataIndex: 'label',
        key: 'label',
        ellipsis: true,
      },
      {
        title: (t('emulatorsCreateImageInstalled').match(FIRST_WORD_RE) ?? ['Status'])[0],
        dataIndex: 'installed',
        key: 'installed',
        width: 160,
        render: (installed: boolean) =>
          installed ? (
            <Tag color="success" icon={<Codicon name="pass" />}>
              {t('emulatorsCreateImageInstalled')}
            </Tag>
          ) : (
            <Tag color="warning" icon={<Codicon name="cloud-download" />}>
              {t('emulatorsCreateImageDownload')}
            </Tag>
          ),
      },
    ],
    [t],
  );

  const onRowSelectionChange = useCallback(
    (keys: React.Key[]) => {
      setSelectedImage((keys[0] as string) ?? null);
    },
    [setSelectedImage],
  );

  const rowSelection = useMemo(
    () => ({
      type: 'radio' as const,
      selectedRowKeys: selectedImage ? [selectedImage] : [],
      onChange: onRowSelectionChange,
    }),
    [selectedImage, onRowSelectionChange],
  );

  const onImageRowClick = useCallback(
    (record: SystemImage) => ({
      onClick: () => setSelectedImage(record.path),
    }),
    [setSelectedImage],
  );

  return (
    <div>
      <Typography.Title level={5}>{t('emulatorsCreateStep1Title')}</Typography.Title>
      <Typography.Paragraph type="secondary">
        {t('emulatorsCreateStep1Desc')}
      </Typography.Paragraph>

      {Boolean(imagesLoading) && (
        <Space direction="vertical" style={FULL_WIDTH_STYLE} size={12}>
          {[0, 1, 2, 3].map((i) => (
            <Skeleton
              key={i}
              active
              avatar={SKELETON_AVATAR_CIRCLE}
              paragraph={false}
              title={SKELETON_TITLE_WIDTH}
            />
          ))}
        </Space>
      )}
      {Boolean(imagesError) && <Alert type="error" message={imagesError ?? ''} icon={<Codicon name="error" />} showIcon />}
      {!imagesLoading && !imagesError && images.length === 0 && (
        <EmptyText>{t('emulatorsCreateImageNone')}</EmptyText>
      )}

      {!imagesLoading && !imagesError && images.length > 0 && (
        <Table<SystemImage>
          columns={imageColumns}
          dataSource={images}
          rowKey="path"
          size="small"
          pagination={false}
          scroll={TABLE_SCROLL_Y}
          rowSelection={rowSelection}
          onRow={onImageRowClick}
        />
      )}

      {Boolean(installing) && (
        <Alert
          type="info"
          icon={<Codicon name="loading" spin />}
          showIcon
          style={MARGIN_TOP_12_STYLE}
          message={
            <div style={INSTALL_PROGRESS_STYLE}>
              {installProgress || t('emulatorsCreateImageInstalling')}
            </div>
          }
        />
      )}
    </div>
  );
}

// ─── Step 2: device profile ───────────────────────────────────────────────

/** Props for {@link StepDeviceProfile}. */
export interface StepDeviceProfileProps {
  t: Translate;
  devices: string[];
  devicesLoading: boolean;
  selectedDevice: string;
  setSelectedDevice: (device: string) => void;
}

/** Step 2 — pick a device profile (pixel_6, pixel_7, …). */
export function StepDeviceProfile({
  t,
  devices,
  devicesLoading,
  selectedDevice,
  setSelectedDevice,
}: StepDeviceProfileProps): React.ReactElement {
  const deviceOptions = useMemo(
    () => devices.map((d) => ({ value: d, label: d })),
    [devices],
  );

  return (
    <div>
      <Typography.Title level={5}>{t('emulatorsCreateStep2Title')}</Typography.Title>
      <Typography.Paragraph type="secondary">
        {t('emulatorsCreateStep2Desc')}
      </Typography.Paragraph>

      {Boolean(devicesLoading) && (
        <Skeleton.Input active size="default" style={FULL_WIDTH_STYLE} />
      )}
      {!devicesLoading && devices.length === 0 && (
        <EmptyText>{t('emulatorsCreateDeviceNone')}</EmptyText>
      )}

      <Select
        value={selectedDevice}
        onChange={setSelectedDevice}
        style={FULL_WIDTH_STYLE}
        options={deviceOptions}
        suffixIcon={<Codicon name="chevron-down" />}
      />
    </div>
  );
}

// ─── Step 3: name ─────────────────────────────────────────────────────────

/** Props for {@link StepName}. */
export interface StepNameProps {
  t: Translate;
  name: string;
  setName: (name: string) => void;
  nameValid: boolean;
  nameExists: boolean;
}

/** Step 3 — name the new AVD. */
export function StepName({
  t,
  name,
  setName,
  nameValid,
  nameExists,
}: StepNameProps): React.ReactElement {
  const onNameChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => {
      setName(e.target.value);
    },
    [setName],
  );

  return (
    <div>
      <Typography.Title level={5}>{t('emulatorsCreateStep3Title')}</Typography.Title>
      <Typography.Paragraph type="secondary">
        {t('emulatorsCreateStep3Desc')}
      </Typography.Paragraph>

      <Typography.Text>{t('emulatorsCreateNameLabel')}</Typography.Text>
      <Input
        value={name}
        onChange={onNameChange}
        placeholder={t('emulatorsCreateNamePlaceholder')}
        autoFocus
        style={MARGIN_TOP_8_STYLE}
        status={name.length > 0 && (!nameValid || nameExists) ? 'error' : undefined}
      />
      <Typography.Text type="secondary" style={NAME_HINT_STYLE}>
        {t('emulatorsCreateNameHint')}
      </Typography.Text>
      {Boolean(nameExists) && (
        <Alert
          type="error"
          message={t('emulatorsCreateNameExists')}
          icon={<Codicon name="error" />}
          showIcon
          style={MARGIN_TOP_8_STYLE}
        />
      )}
    </div>
  );
}

// ─── Step 4: review ───────────────────────────────────────────────────────

/** Props for {@link StepReview}. */
export interface StepReviewProps {
  t: Translate;
  selectedImageObj: SystemImage | undefined;
  selectedDevice: string;
  name: string;
  creating: boolean;
}

/** Step 4 — review the summary and create the AVD. */
export function StepReview({
  t,
  selectedImageObj,
  selectedDevice,
  name,
  creating,
}: StepReviewProps): React.ReactElement {
  return (
    <div>
      <Typography.Title level={5}>{t('emulatorsCreateStep4Title')}</Typography.Title>
      <Typography.Paragraph type="secondary">
        {t('emulatorsCreateStep4Desc')}
      </Typography.Paragraph>

      <Card size="small" className="create-wizard-summary">
        <Space direction="vertical" style={FULL_WIDTH_STYLE}>
          <div>
            <Typography.Text type="secondary">
              {t('emulatorsCreateSummaryImage')}:
            </Typography.Text>{' '}
            <Typography.Text strong>
              {t('emulatorsCreateImageApiLevel')} {selectedImageObj?.apiDisplay} —{' '}
              {selectedImageObj?.label}
            </Typography.Text>
          </div>
          <div>
            <Typography.Text type="secondary">
              {t('emulatorsCreateSummaryDevice')}:
            </Typography.Text>{' '}
            <Typography.Text strong>{selectedDevice}</Typography.Text>
          </div>
          <div>
            <Typography.Text type="secondary">
              {t('emulatorsCreateSummaryName')}:
            </Typography.Text>{' '}
            <Typography.Text strong>{name.trim()}</Typography.Text>
          </div>
        </Space>
      </Card>

      {Boolean(creating) && (
        <Alert
          type="info"
          message={t('emulatorsCreateCreating')}
          icon={<Codicon name="loading" spin />}
          showIcon
          style={MARGIN_TOP_12_STYLE}
        />
      )}
    </div>
  );
}
