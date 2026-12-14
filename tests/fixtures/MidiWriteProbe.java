import java.io.ByteArrayOutputStream;
import java.util.Arrays;
import javax.sound.midi.*;

public class MidiWriteProbe {
    static void print(Sequence seq, int type) throws Exception {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        int size = MidiSystem.write(seq, type, out);
        if (size != out.size()) throw new AssertionError();
        System.out.println(type+" "+size+" "+seq.getMicrosecondLength()+" "+Arrays.toString(out.toByteArray()));
    }
    public static void main(String[] args) throws Exception {
        Sequence s = new Sequence(Sequence.PPQ, 96);
        Track t = s.createTrack();
        t.add(new MidiEvent(new ShortMessage(ShortMessage.PROGRAM_CHANGE,2,16,0),0));
        t.add(new MidiEvent(new ShortMessage(ShortMessage.NOTE_ON,2,64,80),2));
        t.add(new MidiEvent(new ShortMessage(ShortMessage.NOTE_ON,2,60,70),3));
        t.add(new MidiEvent(new MetaMessage(81,new byte[]{3,(byte)208,(byte)144},3),96));
        t.add(new MidiEvent(new SysexMessage(240,new byte[]{3,4,(byte)247},3),384));
        t.add(new MidiEvent(new ShortMessage(ShortMessage.NOTE_OFF,2,64,0),16384+384));
        print(s,0);
        print(s,1);
        s.createTrack().add(new MidiEvent(new MetaMessage(47,null,0),24000));
        try { print(s,0); throw new AssertionError(); }
        catch (IllegalArgumentException ex) { System.out.println("multi-track"); }
        print(s,1);
        Sequence smpte = new Sequence(Sequence.SMPTE_30DROP,10);
        smpte.createTrack().add(new MidiEvent(new ShortMessage(), 400));
        print(smpte,0);
    }
}
