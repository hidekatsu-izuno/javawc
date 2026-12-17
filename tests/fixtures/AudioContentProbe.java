import java.applet.AudioClip;
import java.io.*;
import java.net.*;

@SuppressWarnings("deprecation")
public class AudioContentProbe {
    static class Source extends URLConnection {
        final String mime;
        final int fail;
        int opens, closed;
        boolean read;
        Source(String mime, int fail) throws Exception {
            super(new URL("file:/probe.wav"));
            this.mime = mime;
            this.fail = fail;
        }
        public String getContentType() { return mime; }
        public void connect() {}
        public InputStream getInputStream() throws IOException {
            if (++opens == fail) throw new IOException("open");
            return new InputStream() {
                public int read() throws IOException {
                    Source.this.read = true;
                    if (fail == 3) throw new IOException("read");
                    return -1;
                }
                public void close() throws IOException {
                    closed++;
                    if (fail == 4) throw new IOException("close");
                }
            };
        }
    }

    static void check(String mime, Class<?>[] types, int fail) throws Exception {
        Source s = new Source(mime, fail);
        String result;
        try {
            Object value = types == null ? s.getContent() : s.getContent(types);
            if (value instanceof AudioClip) {
                AudioClip clip = (AudioClip) value;
                clip.play();
                clip.loop();
                clip.stop();
            }
            result = value == null ? "null" : value instanceof InputStream ? "stream" : value.getClass().getName();
        } catch (IOException e) {
            result = e.getClass().getName() + " " + e.getMessage();
        }
        System.out.println(mime + " " + result + " " + s.opens + " " + s.read + " " + s.closed);
    }

    public static void main(String[] args) throws Exception {
        URL resource = AudioContentProbe.class.getResource("/data/silence.wav");
        System.out.println(resource.getContent() instanceof AudioClip);
        System.out.println(resource.getContent(new Class<?>[]{AudioClip.class}) instanceof AudioClip);
        System.out.println(resource.getContent(new Class<?>[]{InputStream.class}) == null);
        for (String mime : new String[]{"audio/wav", "audio/x-wav", "audio/basic", "audio/aiff",
                "audio/x-aiff", "audio/wav;rate=8000", "AUDIO/WAV", "audio/mpeg", "audio/au", "audio/midi"}) {
            check(mime, null, 0);
            check(mime, new Class<?>[]{AudioClip.class}, 0);
            check(mime, new Class<?>[]{javax.sound.sampled.LineListener.class}, 0);
            check(mime, new Class<?>[]{InputStream.class}, 0);
            check(mime, new Class<?>[]{String.class, Object.class}, 0);
        }
        for (int fail = 1; fail <= 4; fail++) check("audio/wav", null, fail);
    }
}
