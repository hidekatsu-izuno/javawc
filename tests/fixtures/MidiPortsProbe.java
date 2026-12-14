import java.util.List;
import javax.sound.midi.*;

public class MidiPortsProbe {
    static void send(Receiver receiver) {
        try {
            receiver.send(new ShortMessage(), -1);
            System.out.println("accepted");
        } catch (IllegalStateException ex) {
            System.out.println(ex.getMessage());
        }
    }

    static void counts(MidiDevice device) {
        System.out.println(device.isOpen() + " " + device.getReceivers().size()
                + " " + device.getTransmitters().size());
    }

    public static void main(String[] args) throws Exception {
        Synthesizer synth = MidiSystem.getSynthesizer();
        Receiver soft = synth.getReceiver();
        System.out.println(((MidiDeviceReceiver)soft).getMidiDevice() == synth);
        synth.getReceivers().clear();
        counts(synth);
        send(soft);
        soft.close();
        counts(synth);

        Sequencer seq = MidiSystem.getSequencer(false);
        Receiver receiver = seq.getReceiver();
        Transmitter tx = seq.getTransmitter();
        System.out.println(((MidiDeviceReceiver)receiver).getMidiDevice() == seq);
        System.out.println(((MidiDeviceTransmitter)tx).getMidiDevice() == seq);
        counts(seq);
        List<Receiver> snapshot = seq.getReceivers();
        List<Transmitter> outputs = seq.getTransmitters();
        try { snapshot.clear(); throw new AssertionError(); }
        catch (UnsupportedOperationException ex) { System.out.println("immutable"); }
        send(receiver);
        System.out.println(tx.getReceiver() == null);
        tx.setReceiver(receiver);
        System.out.println(tx.getReceiver() == receiver);
        seq.close();
        counts(seq);
        seq.open();
        try {
            Receiver second = seq.getReceiver();
            counts(seq);
            System.out.println(snapshot.size() + " " + (snapshot.get(0) == receiver));
            second.close();
            second.close();
            send(second);
            tx.close();
            tx.setReceiver(null);
            System.out.println(tx.getReceiver() == receiver);
            System.out.println(outputs.get(0) == tx);
            counts(seq);
            seq.getTransmitter().setReceiver(receiver);
            send(receiver);
        } finally {
            seq.close();
        }
        counts(seq);
        send(receiver);
        seq.open();
        try {
            send(receiver);
            send(seq.getReceiver());
        } finally {
            seq.close();
        }
    }
}
