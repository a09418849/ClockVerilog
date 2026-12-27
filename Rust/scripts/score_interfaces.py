"""Independent models for the I2C and pipeline transcripts."""


def score_pipeline(lines):
    rows = [line.split()[1:] for line in lines if line.startswith("PIPE ")]
    if len(rows) != 100:
        raise AssertionError(f"expected 100 pipeline samples, got {len(rows)}")
    totals = []
    for index, fields in enumerate(rows):
        if len(fields) != 7 or int(fields[0]) != index:
            raise AssertionError(f"invalid pipeline sample {index}: {fields}")
        a, c, d, offset = (int(value, 16) for value in fields[1:5])
        if index >= 1 and int(fields[5], 16) != totals[index-1]:
            raise AssertionError(f"wrong one-stage pipeline value at sample {index}")
        if index >= 2 and int(fields[6], 16) != totals[index-2]:
            raise AssertionError(f"wrong two-stage pipeline value at sample {index}")
        totals.append(((a*d) + (c*d) + offset) & 0xffffffff)
    return {"passed": True, "samples": len(rows), "one_stage_checks": 99, "two_stage_checks": 98}


def score_i2c(lines):
    def collect(tag):
        return [line.split()[1:] for line in lines if line.split()[:1] == [tag]]

    expected = {
        "I2C_ADDR": [["a4"], ["a5"], ["a4"], ["a4"]],
        "I2C_WRITE": [["a6"], ["a6"]],
        "I2C_ACK": [["0"], ["0"], ["0"], ["1"], ["0"], ["1"]],
        "I2C_READ_END": [["1"]],
        "I2C_STOP": [[], [], [], []],
    }
    for tag, want in expected.items():
        if collect(tag) != want:
            raise AssertionError(f"{tag}: expected {want}, got {collect(tag)}")
    done = collect("I2C_DONE")
    status = [row[:3] for row in done]
    if status != [["0", "0", "0"], ["1", "0", "0"], ["0", "1", "0"], ["0", "1", "0"]]:
        raise AssertionError(f"unexpected I2C direction/error/busy status: {status}")
    if done[1][3] != "5b":
        raise AssertionError(f"I2C stretched read returned {done[1][3]} instead of 5b")
    return {"passed": True, "transactions": 4, "addresses": 4, "write_bytes": 2,
            "read_bytes": 1, "ack_observations": 6, "stop_observations": 4,
            "coverage": ["write", "read with clock stretch", "address NACK", "data NACK"]}
