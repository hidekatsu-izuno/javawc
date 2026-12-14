import java.util.Arrays;
import javax.sound.sampled.AudioFormat;
import javax.sound.sampled.AudioFormat.Encoding;
import javax.sound.sampled.AudioSystem;

public class SampledTargetsProbe {
    static final Encoding[] codecs = {Encoding.PCM_SIGNED, Encoding.PCM_UNSIGNED,
            Encoding.PCM_FLOAT, Encoding.ALAW, Encoding.ULAW, new Encoding("custom")};

    static void check(AudioFormat source) {
        System.out.println(source + " -> " + Arrays.toString(AudioSystem.getTargetEncodings(source)));
        for (Encoding target : codecs) {
            AudioFormat[] formats = AudioSystem.getTargetFormats(target, source);
            System.out.println(target + " " + formats.length);
            for (AudioFormat f : formats) {
                System.out.println(f.getEncoding() + "/" + f.getSampleRate() + "/" +
                        f.getSampleSizeInBits() + "/" + f.getChannels() + "/" +
                        f.getFrameSize() + "/" + f.getFrameRate() + "/" +
                        f.isBigEndian() + "/" + (source == f));
            }
        }
    }

    public static void main(String[] args) {
        for (Encoding source : codecs) {
            System.out.println(source + " -> " + Arrays.toString(AudioSystem.getTargetEncodings(source)));
            for (int bits : new int[]{8, 16, 24, 32, 64}) {
                check(new AudioFormat(source, 44100, bits, 2, bits / 4, 44100, false));
            }
        }
        check(new AudioFormat(8000, 16, 1, true, true));
        check(new AudioFormat(Encoding.PCM_SIGNED, 8000, 16, 1, 4, 8000, true));
        check(new AudioFormat(Encoding.PCM_UNSIGNED, 8000, 8, 1, 1, 8000, true));
        try { AudioSystem.getTargetFormats(null, new AudioFormat(8000, 16, 1, true, true)); }
        catch (NullPointerException expected) { System.out.println("null encoding"); }
        try { AudioSystem.getTargetEncodings((AudioFormat) null); }
        catch (NullPointerException expected) { System.out.println("null format"); }
    }
}
