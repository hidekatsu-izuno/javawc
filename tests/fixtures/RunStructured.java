public class RunStructured {
    public static void main(String[] args) {
        for(int i : new int[]{-3,0,1,2}) {
            System.out.println(StructuredMath.choose(i)+" "+StructuredMath.sign(i)+" "
                +StructuredMath.early(i)+" "+StructuredMath.divide(i)+" "+StructuredMath.multi(i));
        }
    }
}
