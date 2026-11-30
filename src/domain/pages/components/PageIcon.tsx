import { useAttachmentUrl } from '@/domain/pages/queries/pages';
import Icon from '@/shared/components/icon/Icon';

const IMAGE_PREFIX = 'attachment:';

/** `icon` value for an image icon: one of the page's attachments. */
export const imageIcon = (file: string) => `${IMAGE_PREFIX}${file}`;

/** A page's icon: its emoji, its image, or the default page glyph. Decorative. */
export default function PageIcon({ page, size }: { page: { id: string; icon?: string; kind?: string }; size: number }) {
  // queries
  const file = page.icon?.startsWith(IMAGE_PREFIX) ? page.icon.slice(IMAGE_PREFIX.length) : undefined;
  const { url } = useAttachmentUrl(page.id, file);

  if (file) {
    // Until the URL resolves (or if the file is missing) the glyph holds the place.
    return url ? (
      <img
        src={url}
        alt=""
        width={size}
        height={size}
        className="rounded object-cover"
        style={{ width: size, height: size }}
      />
    ) : (
      <Icon name={page.kind === 'database' ? 'database' : 'page'} size={size} />
    );
  }

  return page.icon ? (
    <span style={{ fontSize: size, lineHeight: 1 }}>{page.icon}</span>
  ) : (
    <Icon name={page.kind === 'database' ? 'database' : 'page'} size={size} />
  );
}
