import java.io.File;
import java.io.FileNotFoundException;
import javax.sound.SoundClip;

public class SoundClipProbe {
    public static void main(String[] args) throws Exception {
        try { SoundClip.createSoundClip(null); throw new AssertionError(); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        try { SoundClip.createSoundClip(new File("missing.wav")); throw new AssertionError(); }
        catch (FileNotFoundException e) { System.out.println("missing"); }
        for (String path : new String[]{"silence.wav", "invalid.wav"}) {
            SoundClip clip = SoundClip.createSoundClip(new File(path));
            System.out.println(clip.canPlay());
            clip.play();
            System.out.println(clip.isPlaying());
            clip.loop();
            clip.stop();
            System.out.println(clip.isPlaying());
        }
    }
}
