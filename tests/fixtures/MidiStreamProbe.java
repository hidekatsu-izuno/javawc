import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import javax.sound.midi.*;

public class MidiStreamProbe {
    public static void main(String[] args) throws Exception {
        Sequencer s = MidiSystem.getSequencer(false);
        Sequencer.SyncMode[] master = s.getMasterSyncModes();
        Sequencer.SyncMode[] slave = s.getSlaveSyncModes();
        System.out.println(master.length + " " + master[0] + " " + slave.length + " " + slave[0]);
        master[0] = slave[0] = null;
        s.setMasterSyncMode(Sequencer.SyncMode.MIDI_SYNC);
        s.setSlaveSyncMode(Sequencer.SyncMode.MIDI_TIME_CODE);
        System.out.println(s.getMasterSyncMode() == Sequencer.SyncMode.INTERNAL_CLOCK);
        System.out.println(s.getSlaveSyncMode() == Sequencer.SyncMode.NO_SYNC);
        System.out.println(s.getMasterSyncModes()[0] == s.getMasterSyncMode());
        System.out.println(s.getSlaveSyncModes()[0] == s.getSlaveSyncMode());

        Sequence seq = new Sequence(Sequence.PPQ, 100);
        seq.createTrack().add(new MidiEvent(new ShortMessage(), 250));
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        MidiSystem.write(seq, 0, out);
        s.setSequence(new ByteArrayInputStream(out.toByteArray()));
        System.out.println(s.getSequence().getResolution() + " " + s.getTickLength());
        Sequence loaded = s.getSequence();
        try {
            s.setSequence(new ByteArrayInputStream(new byte[32]));
            throw new AssertionError();
        } catch (InvalidMidiDataException ex) {
            System.out.println(loaded == s.getSequence());
        }
        s.open();
        try {
            s.setSequence((InputStream)null);
            System.out.println(s.getSequence() == null);
        } finally { s.close(); }
    }
}
