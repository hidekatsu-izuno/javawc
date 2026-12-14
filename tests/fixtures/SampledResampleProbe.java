import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.util.Arrays;
import javax.sound.sampled.AudioFormat;
import javax.sound.sampled.AudioInputStream;
import javax.sound.sampled.AudioSystem;

public class SampledResampleProbe {
    // Two 512-frame source blocks plus a short block.
    private static final int FRAMES = 1103;

    private static byte[] samples(int channels, boolean floating) {
        int width = floating ? 4 : 2;
        byte[] bytes = new byte[FRAMES * channels * width];
        for (int i = 0; i < FRAMES * channels; i++) {
            int sample = (short) (i * 7919 + 12345);
            int bits = floating ? Float.floatToRawIntBits(sample / 32768.0f) : sample;
            for (int j = 0; j < width; j++)
                bytes[i * width + j] = (byte) (bits >>> (8 * j));
        }
        return bytes;
    }

    private static int read(AudioInputStream stream, int frames) throws IOException {
        int size = stream.getFormat().getFrameSize();
        byte[] buf = new byte[frames * size + 7];
        Arrays.fill(buf, (byte) 0x55);
        int bytes = stream.read(buf, 3, frames * size);
        if (bytes == 0 || (bytes > 0 && bytes % size != 0)) throw new AssertionError(bytes);
        int count = bytes < 0 ? -1 : bytes / size;
        System.out.println(frames + " -> " + count + " " + Arrays.hashCode(buf));
        return count;
    }

    private static void convert(int from, int to, int channels, boolean floating) throws IOException {
        AudioFormat.Encoding encoding = floating ? AudioFormat.Encoding.PCM_FLOAT : AudioFormat.Encoding.PCM_SIGNED;
        int bits = floating ? 32 : 16;
        int size = bits / 8 * channels;
        AudioFormat source = new AudioFormat(encoding, from, bits, channels, size, from, false);
        AudioFormat target = new AudioFormat(encoding, to, bits, channels, size, to, false);
        ByteArrayInputStream raw = new ByteArrayInputStream(samples(channels, floating));
        AudioInputStream input = new AudioInputStream(raw, source, FRAMES);
        try (AudioInputStream stream = AudioSystem.getAudioInputStream(target, input)) {
            System.out.println(encoding + " " + channels + " " + from + "->" + stream.getFormat().getSampleRate()
                + " length=" + stream.getFrameLength() + " available=" + stream.available()
                + " mark=" + stream.markSupported());
            int total = read(stream, 3);
            total += read(stream, 17);
            // Save the interpolation state just before the first refill.
            total += read(stream, 512 * to / from - total - 11);
            stream.mark(128 * size);
            read(stream, 37);
            stream.reset();
            total += read(stream, 37);
            long skipped = stream.skip(13 * size + 1);
            System.out.println("skip=" + skipped + " available=" + stream.available());
            total += (int) (skipped / size);
            total += read(stream, 7);
            int count;
            while ((count = read(stream, 193)) != -1) {
                total += count;
                if (total > 3 * FRAMES) throw new AssertionError("missing EOF");
            }
            System.out.println("frames=" + total + " eof=" + stream.read(new byte[size]));
        }
    }

    private static void downmix() throws IOException {
        AudioFormat source = new AudioFormat(32000, 16, 3, false, true);
        AudioFormat target = new AudioFormat(AudioFormat.Encoding.PCM_FLOAT,
                44100, 32, 1, 4, 44100, true);
        byte[] data = samples(3, false);
        AudioInputStream input = new AudioInputStream(new ByteArrayInputStream(data), source, FRAMES);
        try (AudioInputStream stream = AudioSystem.getAudioInputStream(target, input)) {
            System.out.println(AudioSystem.isConversionSupported(target, source));
            // The first interpolation window starts with silence, even for unsigned PCM.
            stream.mark(20000);
            read(stream, 800);
            stream.reset();
            read(stream, 800);
            read(stream, 1000);
            read(stream, 1);
        }
    }

    public static void main(String[] args) throws IOException {
        convert(44100, 48000, 2, false);
        convert(48000, 44100, 1, true);
        convert(8000, 16000, 2, true);
        convert(16000, 8000, 1, false);
        downmix();
    }
}
