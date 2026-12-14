import javax.sound.sampled.*;
import java.io.*;
import java.util.Arrays;

public class SampledPcmProbe {
    public static void main(String[] args) throws Exception {
        byte[] raw = {0, 1, 2, 3, 4, 5, 6, 7};
        AudioFormat mono = new AudioFormat(8000, 8, 1, false, false);
        AudioInputStream source = new AudioInputStream(new ByteArrayInputStream(raw), mono, raw.length);
        AudioInputStream signed = AudioSystem.getAudioInputStream(AudioFormat.Encoding.PCM_SIGNED, source);
        byte[] out = new byte[10];
        System.out.println(signed.read(out, 1, 8) + " " + Arrays.toString(out));
        AudioFormat a = new AudioFormat(44100, 16, 2, true, false);
        AudioFormat b = new AudioFormat(44100, 16, 2, true, true);
        source = new AudioInputStream(new ByteArrayInputStream(raw), a, 2);
        AudioInputStream swap = AudioSystem.getAudioInputStream(b, source);
        System.out.println(swap.read(out, 1, 8) + " " + Arrays.toString(out));
        ByteArrayInputStream partial = new ByteArrayInputStream(raw) {
            public int read(byte[] dst, int offset, int count) {
                return super.read(dst, offset, Math.min(3, count));
            }
        };
        source = new AudioInputStream(partial, a, 2);
        System.out.println(source.read(out));
        source.mark(10);
        System.out.println(source.read(out) + " " + Arrays.toString(out));
        source.reset();
        System.out.println(source.read(out) + " " + Arrays.toString(out));
        System.out.println(source.read(out) + " " + Arrays.toString(out));
    }
}
