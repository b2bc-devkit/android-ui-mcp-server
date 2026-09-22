/**
 * `WizardStepCard` — the uniform wrapper for every wizard step: a small
 * `step-card` surface with a level-5 title followed by the step body.
 */

import { Card, Typography } from 'antd';
import type React from 'react';

/**
 * Props for the {@link WizardStepCard} component.
 */
export interface WizardStepCardProps {
  /** Step title (usually a translated string). */
  title: React.ReactNode;
  /** Step body content. */
  children: React.ReactNode;
}

/**
 * Renders one wizard step card.
 *
 * @param props - The {@link WizardStepCardProps} for the component.
 * @returns The step card element.
 */
export function WizardStepCard({
  title,
  children,
}: WizardStepCardProps): React.ReactElement {
  return (
    <Card className="step-card" size="small">
      <Typography.Title level={5}>{title}</Typography.Title>
      {children}
    </Card>
  );
}
