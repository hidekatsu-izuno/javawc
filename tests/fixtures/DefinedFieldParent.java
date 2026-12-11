public class DefinedFieldParent implements DefinedFieldProbe.Shared {
    public int marker = 11;
    public long inherited = 23;

    public long parentValues() {
        return marker + inherited;
    }
}
