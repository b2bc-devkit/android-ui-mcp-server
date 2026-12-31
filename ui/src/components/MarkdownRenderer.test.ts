import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { MarkdownRenderer } from './MarkdownRenderer.js';

function render(markdown: string): string {
  return renderToStaticMarkup(createElement(MarkdownRenderer, null, markdown));
}

describe('MarkdownRenderer', () => {
  it('hides HTML synchronization comments while rendering the generated table', () => {
    const html = render([
      'Parameters',
      '',
      '<!-- TOOL_PARAMETERS_START -->',
      '',
      '| Parameter | Type |',
      '| --- | --- |',
      '| count | number |',
      '',
      '<!-- TOOL_PARAMETERS_END -->',
    ].join('\n'));

    expect(html).not.toContain('TOOL_PARAMETERS_START');
    expect(html).not.toContain('TOOL_PARAMETERS_END');
    expect(html).toContain('<table');
    expect(html).toContain('count');
  });

  it('preserves comment-like text inside inline code', () => {
    const html = render('Use `<!-- not a sync marker -->` in HTML.');

    expect(html).toContain('&lt;!-- not a sync marker --&gt;');
  });
});
