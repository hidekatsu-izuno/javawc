int value = initialize();

int initialize() {
    System.out.println("initialized");
    return 42;
}

void main(String[] args) {
    System.out.println(value + " " + args[0] + " " + args[1]);
}
