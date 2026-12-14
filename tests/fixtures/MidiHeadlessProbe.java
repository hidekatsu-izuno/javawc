import javax.sound.midi.*;

public class MidiHeadlessProbe {
    public static void main(String[] args) throws Exception {
        for (MidiDevice.Info info : MidiSystem.getMidiDeviceInfo()) {
            MidiDevice device = MidiSystem.getMidiDevice(info);
            System.out.println(info+" "+info.getVendor()+" "+info.getDescription()+" "+info.getVersion());
            System.out.println(device.isOpen()+" "+device.getMaxReceivers()+" "+device.getMaxTransmitters());
        }
        Synthesizer synth = MidiSystem.getSynthesizer();
        try { MidiSystem.getReceiver().close(); throw new AssertionError(); }
        catch (MidiUnavailableException e) { System.out.println("receiver " + e.getMessage()); }
        try { MidiSystem.getTransmitter().close(); throw new AssertionError(); }
        catch (MidiUnavailableException e) { System.out.println("transmitter " + e.getMessage()); }
        try { synth.getTransmitter().close(); throw new AssertionError(); }
        catch (MidiUnavailableException e) { System.out.println("synth transmitter " + e.getMessage()); }
        try { MidiSystem.getSequencer().close(); throw new AssertionError(); }
        catch (MidiUnavailableException e) { System.out.println("connected " + e.getMessage()); }
        System.out.println(synth.isOpen()+" "+synth.getMaxPolyphony()+" "+synth.getLatency());
        try {
            synth.open();
            System.out.println("opened");
        } catch (MidiUnavailableException unavailable) {
            System.out.println(unavailable.getMessage());
        } finally { synth.close(); }
        Sequencer seq = MidiSystem.getSequencer(false);
        System.out.println(seq.isOpen()+" "+seq.getTempoInBPM()+" "+seq.getTempoInMPQ());
        Sequence music = new Sequence(Sequence.PPQ,100);
        music.createTrack().add(new MidiEvent(new ShortMessage(), 100));
        seq.setSequence(music);
        System.out.println(seq.getTickLength()+" "+seq.getMicrosecondLength());
        seq.close();
    }
}
