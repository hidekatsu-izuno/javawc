import java.io.*;
import java.util.Arrays;
import javax.sound.sampled.*;
import static javax.sound.sampled.AudioFormat.Encoding.*;

public class SampledChannelsProbe {
    private static AudioInputStream input(AudioFormat format) {
        byte[] data = new byte[format.getFrameSize() * 18];
        for (int i = 0; i < data.length; i++) data[i] = (byte)(i * 17 - 103);
        return new AudioInputStream(new ByteArrayInputStream(data), format, 18);
    }
    private static void check(int from, int to) throws Exception {
        AudioFormat source = new AudioFormat(48000, 16, from, true, false);
        AudioFormat target = new AudioFormat(PCM_FLOAT, 48000, 32, to, to * 4, 48000, true);
        int frame = target.getFrameSize();
        System.out.println(from + "/" + to + "/" + AudioSystem.isConversionSupported(target, source));
        try (AudioInputStream stream = AudioSystem.getAudioInputStream(target, input(source))) {
            byte[] out = new byte[frame * 10 + 1];
            System.out.println(stream.getFrameLength() + "/" + stream.available() + "/" + stream.markSupported());
            System.out.println(stream.read(out, 0, frame-1) + "/" + stream.skip(frame * 2 + 1));
            stream.mark(512);
            System.out.println(stream.read(out, 1, frame * 10) + "/" + Arrays.hashCode(out) + "/" + stream.available());
            stream.reset();
            System.out.println(stream.read(out, 1, frame * 10) + "/" + Arrays.hashCode(out) + "/" + stream.available());
            System.out.println(stream.read(out) + "/" + Arrays.hashCode(out) + "/" + stream.available());
            System.out.println(stream.read(out));
        }
    }
    public static void main(String[] args) throws Exception {
        for (int from : new int[]{1,2,3}) {
            for (int to : new int[]{1,2,4}) check(from, to);
        }
        AudioFormat source = new AudioFormat(48000, 24, 2, true, true);
        for (AudioFormat.Encoding e : new AudioFormat.Encoding[]{PCM_FLOAT, PCM_UNSIGNED}) {
            AudioInputStream stream = AudioSystem.getAudioInputStream(e, input(source));
            byte[] out = new byte[144];
            System.out.println(stream.getFormat() + "/" + stream.read(out) + "/" + Arrays.hashCode(out));
        }
    }
}
