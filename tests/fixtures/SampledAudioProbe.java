import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.util.Arrays;
import java.util.HashMap;
import javax.sound.sampled.*;

public class SampledAudioProbe {
    private static final byte[] SAMPLES = {0, 1, -2, 3, 4, -5, 6, 7, 8, 9, 10, 11};
    private static final AudioFormat FORMAT = new AudioFormat(44100f, 16, 2, true, false);

    private static AudioInputStream input() {
        return new AudioInputStream(new ByteArrayInputStream(SAMPLES), FORMAT, 3);
    }

    private static void formats() {
        System.out.println(FORMAT);
        System.out.println(new AudioFormat(-1, -1, -1, false, false));
        System.out.println(new AudioFormat(8000, 12, 1, true, true));
        AudioFormat.Encoding signed = new AudioFormat.Encoding("PCM_SIGNED");
        System.out.println(signed.equals(AudioFormat.Encoding.PCM_SIGNED));
        AudioFormat any = new AudioFormat(signed, -1, -1, 2, -1, -1, false);
        System.out.println(FORMAT.matches(any) + "/" + any.matches(FORMAT));
        HashMap<String, Object> tags = new HashMap<>();
        tags.put("label", "sample");
        AudioFormat tagged = new AudioFormat(signed, 44100, 16, 2, 4, 44100, false, tags);
        tags.clear();
        System.out.println(tagged.getProperty("label") + "/" + tagged.properties().size());
        try { tagged.properties().clear(); throw new AssertionError(); }
        catch (UnsupportedOperationException e) { System.out.println("immutable"); }
        System.out.println(AudioSystem.isConversionSupported(FORMAT, FORMAT));
    }

    private static void streams() throws Exception {
        byte[] data = new byte[16];
        AudioInputStream s = input();
        System.out.println(s.getFrameLength() + "/" + s.available() + "/" + s.markSupported());
        try { s.read(); throw new AssertionError(); }
        catch (IOException expected) { System.out.println("whole frames"); }
        System.out.println(s.read(data, 0, 3) + "/" + s.read(data, 1, 7));
        s.mark(12);
        System.out.println(s.skip(7) + "/" + s.available() + "/" + s.read(data, 5, 8));
        s.reset();
        System.out.println(s.read(data, 5, 8) + "/" + s.read(data));
        System.out.println(Arrays.toString(data));
        s.close();
    }

    private static void files() throws Exception {
        for (AudioFileFormat.Type type : new AudioFileFormat.Type[]{
                AudioFileFormat.Type.WAVE, AudioFileFormat.Type.AU, AudioFileFormat.Type.AIFF}) {
            AudioInputStream source = input();
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            int size = AudioSystem.write(source, type, out);
            byte[] file = out.toByteArray();
            System.out.println(type + "/" + size + "/" + Arrays.hashCode(file));
            ByteArrayInputStream bytes = new ByteArrayInputStream(file);
            AudioFileFormat info = AudioSystem.getAudioFileFormat(bytes);
            System.out.println(info + "/" + bytes.available());
            AudioInputStream audio = AudioSystem.getAudioInputStream(bytes);
            byte[] data = new byte[20];
            int count = audio.read(data);
            System.out.println(audio.getFrameLength() + "/" + count + "/" + Arrays.toString(data));
            audio.close();
        }
        try { AudioSystem.getAudioFileFormat(new ByteArrayInputStream(SAMPLES)); throw new AssertionError(); }
        catch (UnsupportedAudioFileException expected) { System.out.println("invalid"); }
    }

    private static void devices() throws Exception {
        DataLine.Info info = new DataLine.Info(SourceDataLine.class, FORMAT);
        System.out.println(info.isFormatSupported(FORMAT) + "/" + info.getFormats().length);
        System.out.println(AudioSystem.getMixerInfo().length + "/" + AudioSystem.isLineSupported(info));
        try { AudioSystem.getMixer(null); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { System.out.println("no mixer"); }
        try { AudioSystem.getLine(info); throw new AssertionError(); }
        catch (IllegalArgumentException expected) { System.out.println("no line"); }
    }

    public static void main(String[] args) throws Exception {
        formats();
        streams();
        files();
        devices();
    }
}
