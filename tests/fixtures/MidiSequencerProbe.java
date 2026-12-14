import javax.sound.midi.*;

public class MidiSequencerProbe {
    static void state(Sequencer s) {
        System.out.println(s.isOpen() + "/" + s.getTempoInBPM() + "/" + s.getTempoInMPQ()
                + "/" + s.getTempoFactor() + "/" + s.getTickPosition() + "/" + s.getTickLength() + "/" + s.getMicrosecondPosition()
                + "/" + s.getLoopStartPoint() + "/" + s.getLoopEndPoint() + "/" + s.getLoopCount());
    }
    public static void main(String[] args) throws Exception {
        Sequencer s = MidiSystem.getSequencer(false);
        try {
            state(s);
            s.setTempoInBPM(90);
            s.setTempoFactor(2);
            s.setTempoFactor(0);
            state(s);
            s.setTempoInMPQ(0);
            state(s);
            s.setTempoInBPM(0);
            state(s);
            s.setTempoInMPQ(600000);
            Sequence seq = new Sequence(Sequence.PPQ,100);
            Track track = seq.createTrack();
            track.add(new MidiEvent(new MetaMessage(81, new byte[]{6, 26, -128}, 3), 0));
            track.add(new MidiEvent(new MetaMessage(81, new byte[]{3, 13, 64}, 3), 50));
            track.add(new MidiEvent(new ShortMessage(), 100));
            s.setSequence(seq);
            s.setTickPosition(55);
            s.setLoopStartPoint(12);
            s.setLoopEndPoint(95);
            s.setLoopCount(Sequencer.LOOP_CONTINUOUSLY);
            state(s);
            try { s.setLoopStartPoint(96); } catch (IllegalArgumentException e) { System.out.println("start"); }
            try { s.setLoopEndPoint(101); } catch (IllegalArgumentException e) { System.out.println("end"); }
            try { s.setLoopEndPoint(11); } catch (IllegalArgumentException e) { System.out.println("reverse"); }
            try { s.setLoopCount(-2); } catch (IllegalArgumentException e) { System.out.println("count"); }
            s.open();
            state(s);
            s.setTickPosition(25);
            state(s);
            s.setTempoFactor(2);
            s.setTempoInMPQ(600000);
            state(s);
            s.setTickPosition(55);
            s.setTickPosition(-1);
            state(s);
            s.setLoopEndPoint(-1);
            s.setLoopCount(5);
            state(s);
            s.setSequence((Sequence)null);
            state(s);
        } finally {s.close();}
        state(s);
    }
}
