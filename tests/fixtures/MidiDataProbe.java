import java.util.Arrays;
import javax.sound.midi.*;

public class MidiDataProbe {
    static void show(MidiMessage message) {
        System.out.println(message.getLength()+" "+message.getStatus()+" "+Arrays.toString(message.getMessage()));
    }
    public static void main(String[] args) throws Exception {
        ShortMessage shortMsg = new ShortMessage();
        show(shortMsg);
        shortMsg.setMessage(ShortMessage.NOTE_ON,4,42,100);
        System.out.println(shortMsg.getCommand()+" "+shortMsg.getChannel()+" "+shortMsg.getData1()+" "+shortMsg.getData2());
        ShortMessage old = (ShortMessage) shortMsg.clone();
        shortMsg.setMessage(ShortMessage.PROGRAM_CHANGE,8,200);
        show(old);
        show(shortMsg);
        System.out.println(shortMsg.getData2());
        shortMsg.setMessage(ShortMessage.START);
        show(shortMsg);
        try { shortMsg.setMessage(ShortMessage.NOTE_OFF, 128, 4); }
        catch (InvalidMidiDataException e) { System.out.println("bad data"); }
        try { shortMsg.setMessage(ShortMessage.NOTE_OFF, 16, 1, 2); }
        catch (InvalidMidiDataException e) { System.out.println("bad channel"); }
        SysexMessage sys = new SysexMessage();
        show(sys);
        byte[] payload = {1, 2, 3, (byte)247};
        sys.setMessage(SysexMessage.SYSTEM_EXCLUSIVE, payload, payload.length);
        payload[1] = 10;
        show(sys);
        System.out.println(Arrays.toString(sys.getData()));
        MetaMessage meta = new MetaMessage();
        show(meta);
        meta.setMessage(81, payload, 3);
        show(meta);
        System.out.println(Arrays.toString(meta.getData()));
        byte[] text = new byte[128]; text[127] = 64;
        meta.setMessage(3,text,128);
        MetaMessage clone = (MetaMessage)meta.clone();
        System.out.println(clone.getType()+" "+clone.getLength()+" "+clone.getMessage()[2]+" "+clone.getData()[127]);
        Sequence sequence = new Sequence(Sequence.PPQ, 24, 1);
        Track track = sequence.getTracks()[0];
        MidiEvent a = new MidiEvent(old,24);
        MidiEvent b = new MidiEvent(shortMsg,12);
        System.out.println(track.add(a)+" "+track.add(b)+" "+track.add(a));
        System.out.println(track.size()+" "+track.get(0).getTick()+" "+track.ticks());
        show(track.get(track.size()-1).getMessage());
        System.out.println(sequence.getTickLength()+" "+sequence.getMicrosecondLength());
        System.out.println(Arrays.toString(MidiSystem.getMidiFileTypes(sequence)));
        Track other = sequence.createTrack();
        other.add(new MidiEvent(new MetaMessage(47,null,0),48));
        System.out.println(other.size()+" "+sequence.getTickLength()+" "+sequence.getMicrosecondLength());
        System.out.println(Arrays.toString(MidiSystem.getMidiFileTypes(sequence)));
        System.out.println(sequence.deleteTrack(other)+" "+track.remove(a)+" "+track.ticks());
        Sequence smpte = new Sequence(Sequence.SMPTE_25,40);
        smpte.createTrack().add(new MidiEvent(old,1000));
        System.out.println(smpte.getMicrosecondLength());
        System.out.println(Sequencer.SyncMode.INTERNAL_CLOCK);
        VoiceStatus status = new VoiceStatus();
        status.note = 64;
        System.out.println(status.active+" "+status.note+" "+new Patch(2,1).getBank());
    }
}
