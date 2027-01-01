"""Drainage routing on a height grid."""
import heapq

import numpy as np
from numba import njit

NX = np.array([1, 1, 0, -1, -1, -1, 0, 1])
NZ = np.array([0, 1, 1, 1, 0, -1, -1, -1])


@njit(cache=True)
def flood_receivers(z, sink):
    """Priority flood from the sinks. Returns each cell's downstream cell and the visit order."""
    rows, cols = z.shape
    recv = np.full(rows * cols, -1, np.int32)
    done = np.zeros(rows * cols, np.bool_)
    order = np.empty(rows * cols, np.int32)
    heap = [(np.float32(0), np.int64(0), np.int32(0)) for _ in range(0)]
    tick = np.int64(0)
    for i in range(rows * cols):
        r, c = i // cols, i % cols
        if sink[r, c] or r == 0 or c == 0 or r == rows - 1 or c == cols - 1:
            edge = r == 0 or c == 0 or r == rows - 1 or c == cols - 1
            done[i] = True
            if edge or not (sink[r - 1, c] and sink[r + 1, c] and sink[r, c - 1] and sink[r, c + 1]):
                heapq.heappush(heap, (z[r, c], tick, np.int32(i)))
                tick += 1
    n = 0
    while heap:
        level, _, i = heapq.heappop(heap)
        order[n] = i
        n += 1
        r, c = i // cols, i % cols
        for k in range(8):
            rr, cc = r + NZ[k], c + NX[k]
            if rr < 0 or cc < 0 or rr >= rows or cc >= cols:
                continue
            j = rr * cols + cc
            if done[j]:
                continue
            done[j] = True
            recv[j] = i
            heapq.heappush(heap, (max(z[rr, cc], level + np.float32(1e-3)), tick, np.int32(j)))
            tick += 1
    return recv, order[:n]


@njit(cache=True)
def steepest_receivers(z, filled_recv, order, sink):
    """Where a cell has a genuinely lower neighbour already visited, prefer the steepest one."""
    rows, cols = z.shape
    rank = np.zeros(rows * cols, np.int32)
    for k in range(len(order)):
        rank[order[k]] = k
    recv = filled_recv.copy()
    for i in order:
        if recv[i] < 0:
            continue
        r, c = i // cols, i % cols
        best, arg = 0.0, recv[i]
        for k in range(8):
            rr, cc = r + NZ[k], c + NX[k]
            if rr < 0 or cc < 0 or rr >= rows or cc >= cols:
                continue
            j = rr * cols + cc
            if rank[j] >= rank[i]:
                continue
            s = (z[r, c] - z[rr, cc]) / (1.0 if k % 2 == 0 else 1.41421356)
            if s > best:
                best, arg = s, j
        recv[i] = arg
    return recv


@njit(cache=True)
def accumulate(recv, order, cell):
    area = np.full(len(recv), cell, np.float32)
    for k in range(len(order) - 1, -1, -1):
        i = order[k]
        if recv[i] >= 0:
            area[recv[i]] += area[i]
    return area
