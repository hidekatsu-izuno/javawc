import java.io.ByteArrayInputStream;
import java.io.FileOutputStream;
import java.util.Arrays;
import javax.sound.sampled.AudioFormat;
import javax.sound.sampled.AudioFormat.Encoding;
import javax.sound.sampled.AudioInputStream;
import javax.sound.sampled.AudioSystem;

public class SampledLawProbe {
    private static AudioInputStream input(byte[] bytes, AudioFormat format) {
        return new AudioInputStream(new ByteArrayInputStream(bytes), format,
                bytes.length / format.getFrameSize());
    }

    private static void check(Encoding law, boolean big) throws Exception {
        AudioFormat pcm = new AudioFormat(8000, 16, 1, true, big);
        AudioFormat compressed = new AudioFormat(law, 8000, 8, 1, 1, 8000, false);
        System.out.println(law + "/" + big + "/" + AudioSystem.isConversionSupported(law, pcm)
                + "/" + AudioSystem.isConversionSupported(pcm, compressed)
                + "/" + AudioSystem.isConversionSupported(law, new AudioFormat(8000, 8, 1, true, big))
                + "/" + AudioSystem.isConversionSupported(law, new AudioFormat(8000, 16, 1, false, big)));
        // Exercise every 16-bit sample, including the bias overflow boundaries.
        byte[] samples = new byte[2 * 65536];
        for (int i = 0; i < 65536; i++) {
            samples[2 * i + (big ? 1 : 0)] = (byte)i;
            samples[2 * i + (big ? 0 : 1)] = (byte)(i >> 8);
        }
        AudioInputStream encoded = AudioSystem.getAudioInputStream(law, input(samples, pcm));
        System.out.println(encoded.getFormat() + "/" + encoded.getFrameLength() + "/" + encoded.available());
        byte[] data = new byte[65540];
        System.out.println(encoded.read(data, 2, 65536) + "/" + Arrays.hashCode(data)
                + "/" + encoded.read(data));
        byte[] codes = new byte[256];
        for (int i = 0; i < codes.length; i++) codes[i] = (byte)i;
        AudioInputStream decoded = AudioSystem.getAudioInputStream(pcm, input(codes, compressed));
        System.out.println(decoded.getFormat() + "/" + decoded.getFrameLength() + "/" + decoded.available());
        byte[] result = new byte[516];
        decoded.mark(256);
        System.out.println(decoded.read(result, 1, 512) + "/" + Arrays.hashCode(result) + "/" + decoded.read(result));
        try (FileOutputStream out = new FileOutputStream(law + "-" + big + ".bin")) {
            out.write(data);
            out.write(result);
        }
        decoded.reset();
        System.out.println(decoded.skip(19) + "/" + decoded.available() + "/" + decoded.read(result, 1, 6)
                + "/" + Arrays.hashCode(result));
        byte[] part = {0, 1, 2, 3, 4, 5, 6, 7};
        AudioInputStream segment = AudioSystem.getAudioInputStream(compressed, input(part, pcm));
        System.out.println(segment.skip(1) + "/" + segment.available() + "/" + segment.read(result, 1, 4)
                + "/" + Arrays.hashCode(result));
        AudioInputStream unsigned = AudioSystem.getAudioInputStream(
                new AudioFormat(8000, 16, 1, false, big), input(part, pcm));
        byte[] copy = new byte[part.length];
        System.out.println(unsigned.read(copy) + "/" + Arrays.toString(copy));
    }

    public static void main(String[] args) throws Exception {
        check(Encoding.ALAW, false);
        check(Encoding.ALAW, true);
        check(Encoding.ULAW, false);
        check(Encoding.ULAW, true);
    }
}
