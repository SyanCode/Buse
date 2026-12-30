import { useEffect, useState } from "react";
import { getPhoto } from "./bridge";
import { usePicture, useBuse } from "./store";
import { useSpeech } from "./text";
import { useNow } from "./ui";

/** Older than this, an image is no longer "now". */
const FRESH = 5000;

export function Camera() {
  const { view } = useBuse();
  const { t } = useSpeech();
  const picture = usePicture();
  const now = useNow(picture ? 2000 : null);
  const online = view.printer?.link === "online";
  const old = picture !== null && now - picture.at > FRESH;
  const missing = !online
    ? t.camera.none
    : view.printer?.cameraError
      ? t.camera.error
      : t.camera.waiting;
  return (
    <figure className="camera">
      {picture ? (
        <img src={picture.url} alt={t.camera.label} className={old ? "old" : ""} />
      ) : (
        <p className="empty">{missing}</p>
      )}
      {old && (
        <figcaption>
          {t.camera.age(t.printer.ago((now - picture.at) / 1000))}. {missing}
        </figcaption>
      )}
    </figure>
  );
}

export function Photo({ id, alt }: { id: number; alt: string }) {
  const [url, setUrl] = useState<string | null>(null);
  useEffect(() => {
    let mine: string | null = null;
    let gone = false;
    void getPhoto(id).then((jpeg) => {
      if (gone || !jpeg.byteLength) return;
      mine = URL.createObjectURL(new Blob([jpeg], { type: "image/jpeg" }));
      setUrl(mine);
    });
    return () => {
      gone = true;
      if (mine) URL.revokeObjectURL(mine);
    };
  }, [id]);
  return url && <img src={url} alt={alt} />;
}
