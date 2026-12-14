import java.io.*;
import java.util.Arrays;
import javax.sound.midi.*;

public class MidiReadProbe {
    static void show(Sequence seq) {
        System.out.println(seq.getResolution() + "/" + seq.getDivisionType() + "/" + seq.getTickLength());
        for (Track track : seq.getTracks()) {
            System.out.println("track " + track.size());
            for (int i = 0; i < track.size(); i++) {
                MidiEvent event = track.get(i);
                System.out.println(event.getTick() + " " + Arrays.toString(event.getMessage().getMessage()));
            }
        }
    }
    public static void main(String[] args) throws Exception {
        Sequence seq = new Sequence(Sequence.PPQ, 480);
        Track notes = seq.createTrack();
        notes.add(new MidiEvent(new ShortMessage(ShortMessage.NOTE_ON, 0, 61, 75), 0));
        notes.add(new MidiEvent(new ShortMessage(ShortMessage.NOTE_ON, 0, 62, 65), 240));
        notes.add(new MidiEvent(new ShortMessage(ShortMessage.NOTE_OFF, 0, 61, 0), 480));
        Track text = seq.createTrack();
        text.add(new MidiEvent(new MetaMessage(1, new byte[]{65,66,67}, 3), 0));
        text.add(new MidiEvent(new SysexMessage(240, new byte[]{8,9,(byte)247}, 3), 321));
        ByteArrayOutputStream sink = new ByteArrayOutputStream();
        MidiSystem.write(seq, 1, sink);
        byte[] bytes = sink.toByteArray();
        ByteArrayInputStream input = new ByteArrayInputStream(bytes);
        MidiFileFormat header = MidiSystem.getMidiFileFormat(input);
        System.out.println(header.getType() + "/" + header.getResolution() + "/" + header.getByteLength());
        if (input.available() != bytes.length) throw new AssertionError("header consumed stream");
        show(MidiSystem.getSequence(input));
        File file = new File("test.mid");
        MidiSystem.write(seq, 1, file);
        System.out.println(MidiSystem.getMidiFileFormat(file).getByteLength());
        show(MidiSystem.getSequence(file));
        bytes[0] = 0;
        try { MidiSystem.getSequence(new ByteArrayInputStream(bytes)); throw new AssertionError(); }
        catch (InvalidMidiDataException ex) { System.out.println("invalid"); }
    }
}
