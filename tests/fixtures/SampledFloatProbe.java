import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.FileOutputStream;
import java.util.Arrays;
import javax.sound.sampled.AudioFormat;
import javax.sound.sampled.AudioInputStream;
import javax.sound.sampled.AudioSystem;
import static javax.sound.sampled.AudioFormat.Encoding.*;

public class SampledFloatProbe {
    private static final double[] VALUES = {
        -1.25, -1.0, -0.75, -0.5, -0.125, -0.00001, -0.0, 0.0,
        0.00001, 0.125, 0.5, 0.75, 0.999999999, 1.0, 1.25, 1.0 / 3.0
    };
    private static final int FRAMES = VALUES.length / 2;

    private static byte[] samples(AudioFormat format) {
        int bits = format.getSampleSizeInBits();
        int width = bits / 8;
        long mid = 1L << (bits - 1);
        // Raw integer patterns on both sides of zero and the sign transition.
        long[] integers = {
            0, 1, 2, mid / 4, mid / 2, mid - 2, mid - 1, mid,
            mid + 1, mid + 2, mid + mid / 2, -4, -3, -2, -1, 0x12345678
        };
        byte[] data = new byte[3 + FRAMES * format.getFrameSize() + 5];
        Arrays.fill(data, (byte) 0x5a);
        for (int i = 0; i < VALUES.length; i++) {
            long value = integers[i];
            if (format.getEncoding() == PCM_FLOAT) {
                value = bits == 32 ? Float.floatToRawIntBits((float) VALUES[i])
                                   : Double.doubleToRawLongBits(VALUES[i]);
            }
            for (int j = 0; j < width; j++) {
                int index = format.isBigEndian() ? width - 1 - j : j;
                data[3 + i * width + index] = (byte) (value >>> (8 * j));
            }
        }
        return data;
    }

    private static String label(AudioFormat f) {
        return f.getEncoding() + "/" + f.getSampleSizeInBits() + (f.isBigEndian() ? "BE" : "LE");
    }

    private static void convert(AudioFormat source, AudioFormat target, FileOutputStream file) throws IOException {
        ByteArrayInputStream bytes = new ByteArrayInputStream(samples(source), 3, FRAMES * source.getFrameSize());
        AudioInputStream input = new AudioInputStream(bytes, source, FRAMES);
        try (AudioInputStream stream = AudioSystem.getAudioInputStream(target, input)) {
            AudioFormat actual = stream.getFormat();
            int frameSize = actual.getFrameSize();
            byte[] output = new byte[5 + FRAMES * frameSize + 7];
            Arrays.fill(output, (byte) 0x33);
            // Nonzero offsets and a short final read. Include guard bytes in the hash.
            int pos = 5;
            int limit = pos + FRAMES * frameSize;
            while (pos < limit) {
                int count = stream.read(output, pos, Math.min(3 * frameSize, limit - pos));
                if (count <= 0 || count % frameSize != 0) throw new AssertionError(label(target));
                pos += count;
            }
            file.write(output);
            int eof = stream.read(new byte[frameSize]);
            System.out.println(label(source) + " -> " + label(target) + " " + label(actual)
                + " " + actual.getChannels() + "/" + frameSize + "/" + actual.getSampleRate()
                + "/" + actual.getFrameRate() + "/" + stream.getFrameLength()
                + " " + Arrays.hashCode(output) + " " + eof);
        }
    }

    public static void main(String[] args) throws IOException {
        AudioFormat[] formats = new AudioFormat[24];
        int count = 0;
        for (AudioFormat.Encoding encoding : new AudioFormat.Encoding[]{PCM_SIGNED, PCM_UNSIGNED, PCM_FLOAT}) {
            int[] sizes = encoding == PCM_FLOAT ? new int[]{32, 64} : new int[]{8, 16, 24, 32, 64};
            for (int bits : sizes) {
                for (boolean bigEndian : new boolean[]{false, true}) {
                    formats[count++] = new AudioFormat(encoding, 44100, bits, 2, 2 * (bits / 8), 44100, bigEndian);
                }
            }
        }
        try (FileOutputStream file = new FileOutputStream("pcm.bin")) {
            for (AudioFormat source : formats) {
                for (AudioFormat target : formats) {
                    convert(source, target, file);
                }
            }
        }
    }
}
